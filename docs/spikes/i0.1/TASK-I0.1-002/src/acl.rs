//! Windows security-descriptor plumbing: build a DACL from SDDL, read the real
//! DACL back off a live kernel object, and audit every ACE.
//!
//! This is the AC-01 evidence source: the audit output is produced from
//! `GetSecurityInfo`/`GetNamedSecurityInfoW` + `GetAclInformation`/`GetAce` on
//! the object that actually served the connection, not from the SDDL string we
//! asked for.

#![cfg(windows)]

use serde_json::{json, Value};
use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, LocalFree, ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, GetSecurityInfo,
    SetNamedSecurityInfoW, SE_FILE_OBJECT, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    AclSizeInformation, GetAce, GetAclInformation, GetSecurityDescriptorDacl, GetTokenInformation,
    LookupAccountSidW, TokenUser, ACL, ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub const SDDL_REVISION_1: u32 = 1;
pub const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
pub const ACCESS_DENIED_ACE_TYPE: u8 = 1;

const SID_EVERYONE: &str = "S-1-1-0";
const SID_ANONYMOUS: &str = "S-1-5-7";
const SID_AUTHENTICATED_USERS: &str = "S-1-5-11";
const SID_INTERACTIVE: &str = "S-1-5-4";
const SID_USERS: &str = "S-1-5-32-545";
const SID_SYSTEM: &str = "S-1-5-18";

#[repr(C)]
struct AceHeader {
    ace_type: u8,
    ace_flags: u8,
    ace_size: u16,
}

/// Offset of `SidStart` inside `ACCESS_ALLOWED_ACE`/`ACCESS_DENIED_ACE`.
const SID_OFFSET: usize = 8;

fn wide(text: &str) -> Vec<u16> {
    let mut out: Vec<u16> = OsStr::new(text).encode_wide().collect();
    out.push(0);
    out
}

/// The DACL we ask Windows to install: SYSTEM + the current user, nothing else.
pub fn sddl_for_current_user(sid: &str, inheritable: bool) -> String {
    let inherit = if inheritable { "OICI" } else { "" };
    // `P` = protected DACL (parent ACEs cannot be inherited in).
    format!("D:P(A;{inherit};FA;;;SY)(A;{inherit};FA;;;{sid})")
}

/// Every SID held by this process token: user, groups and restricting SIDs.
///
/// Used to explain each ACE we read back: if a SID is in this list, the ACE does
/// not widen access beyond the identity that created the object.
pub fn current_token_sids() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(sid) = current_user_sid_string() {
        out.push(sid);
    }
    out.extend(token_information_sids(SECURITY_TOKEN_CLASS_GROUPS));
    out.extend(token_information_sids(SECURITY_TOKEN_CLASS_RESTRICTED));
    out
}

/// `TokenGroups` (2) and `TokenRestrictedSids` (11).
const SECURITY_TOKEN_CLASS_GROUPS: i32 = 2;
const SECURITY_TOKEN_CLASS_RESTRICTED: i32 = 11;

fn token_information_sids(class: i32) -> Vec<String> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: pseudo-handle + valid out-param.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Vec::new();
        }
        let mut len: u32 = 0;
        GetTokenInformation(token, class, ptr::null_mut(), 0, &mut len);
        if len == 0 {
            CloseHandle(token);
            return Vec::new();
        }
        let mut buf = vec![0u8; len as usize];
        if GetTokenInformation(token, class, buf.as_mut_ptr().cast(), len, &mut len) == 0 {
            CloseHandle(token);
            return Vec::new();
        }
        CloseHandle(token);
        // TOKEN_GROUPS: { GroupCount: u32, pad, Groups: [SID_AND_ATTRIBUTES; N] }
        // SID_AND_ATTRIBUTES on x64 is { Sid: ptr (8), Attributes: u32 (4) } => 16 bytes
        let count = *(buf.as_ptr() as *const u32) as usize;
        let base = buf.as_ptr() as usize + 8;
        let entry = 16usize;
        let mut out = Vec::with_capacity(count);
        for index in 0..count {
            let sid_ptr = *((base + index * entry) as *const *mut c_void);
            if sid_ptr.is_null() {
                continue;
            }
            if let Some(text) = sid_to_string(sid_ptr) {
                out.push(text);
            }
        }
        out
    }
}

/// Hex SID string (`S-1-5-21-...`) of the user running this process.
pub fn current_user_sid_string() -> Result<String, String> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: GetCurrentProcess() is a pseudo-handle; `token` is a valid out-param.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(format!("OpenProcessToken failed (win32={})", GetLastError()));
        }
    }
    let mut len: u32 = 0;
    // SAFETY: sizing call; then a correctly sized buffer.
    unsafe {
        GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut len);
        if len == 0 {
            CloseHandle(token);
            return Err("GetTokenInformation returned zero length".to_string());
        }
        let mut buf = vec![0u8; len as usize];
        if GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) == 0 {
            let err = GetLastError();
            CloseHandle(token);
            return Err(format!("GetTokenInformation(TokenUser) failed (win32={err})"));
        }
        CloseHandle(token);
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        sid_to_string(user.User.Sid).ok_or_else(|| "ConvertSidToStringSidW failed".to_string())
    }
}

unsafe fn sid_to_string(sid: *mut c_void) -> Option<String> {
    #[link(name = "advapi32")]
    extern "system" {
        fn ConvertSidToStringSidW(sid: *mut c_void, out: *mut *mut u16) -> i32;
    }
    let mut out: *mut u16 = ptr::null_mut();
    if ConvertSidToStringSidW(sid, &mut out) == 0 || out.is_null() {
        return None;
    }
    let text = from_wide(out);
    LocalFree(out as *mut c_void);
    Some(text)
}

unsafe fn from_wide(ptr: *const u16) -> String {
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}

unsafe fn lookup_account(sid: *mut c_void) -> Option<String> {
    let mut name = vec![0u16; 256];
    let mut domain = vec![0u16; 256];
    let mut name_len = name.len() as u32;
    let mut domain_len = domain.len() as u32;
    let mut use_type = 0i32;
    if LookupAccountSidW(
        ptr::null(),
        sid,
        name.as_mut_ptr(),
        &mut name_len,
        domain.as_mut_ptr(),
        &mut domain_len,
        &mut use_type,
    ) == 0
    {
        return None;
    }
    let n = from_wide(name.as_ptr());
    let d = from_wide(domain.as_ptr());
    if d.is_empty() {
        Some(n)
    } else {
        Some(format!("{d}\\{n}"))
    }
}

/// A `SECURITY_DESCRIPTOR` parsed from SDDL plus the buffers that own it.
pub struct OwnedSecurityDescriptor {
    buffer: *mut c_void,
    dacl: *mut ACL,
    pub sddl_requested: String,
}

impl OwnedSecurityDescriptor {
    pub fn from_sddl(sddl: &str) -> Result<Self, String> {
        let w = wide(sddl);
        let mut sd: *mut c_void = ptr::null_mut();
        // SAFETY: `w` is NUL-terminated UTF-16; out-param is valid.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                ptr::null_mut(),
            )
        };
        if ok == 0 || sd.is_null() {
            return Err(format!(
                "ConvertStringSecurityDescriptorToSecurityDescriptorW failed (win32={}) sddl={sddl}",
                unsafe { GetLastError() }
            ));
        }
        let mut present: i32 = 0;
        let mut dacl: *mut ACL = ptr::null_mut();
        let mut defaulted: i32 = 0;
        // SAFETY: `sd` is a valid self-relative descriptor.
        unsafe {
            if GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted) == 0 {
                let err = GetLastError();
                LocalFree(sd);
                return Err(format!("GetSecurityDescriptorDacl failed (win32={err})"));
            }
        }
        Ok(Self {
            buffer: sd,
            dacl,
            sddl_requested: sddl.to_string(),
        })
    }

    pub fn as_void(&self) -> *mut c_void {
        self.buffer
    }

    pub fn dacl(&self) -> *mut ACL {
        self.dacl
    }

    /// `SECURITY_ATTRIBUTES` borrowing this descriptor (valid for our lifetime).
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.buffer,
            bInheritHandle: 0,
        }
    }
}

impl Drop for OwnedSecurityDescriptor {
    fn drop(&mut self) {
        if !self.buffer.is_null() {
            // SAFETY: allocated by LocalAlloc inside the conversion API.
            unsafe { LocalFree(self.buffer) };
            self.buffer = ptr::null_mut();
        }
    }
}

#[derive(Debug, Clone)]
pub struct Principal {
    pub sid: String,
    pub account: Option<String>,
    pub ace_type: String,
    pub access_mask: u32,
    /// True when this SID is held by the process that created the object, so the
    /// ACE cannot widen access to any other principal.
    pub in_current_token: bool,
    /// The well-known "broad" principals an ACL must never contain.
    pub is_broad: bool,
}

/// The full ACL audit result that goes into evidence.
#[derive(Debug, Clone)]
pub struct DaclAudit {
    pub target: String,
    pub principals: Vec<Principal>,
    pub has_everyone: bool,
    pub has_anonymous: bool,
    pub has_authenticated_users: bool,
    pub has_interactive: bool,
    pub has_builtin_users: bool,
    pub has_system: bool,
    pub current_user_present: bool,
    pub current_user_sid: String,
    pub raw_sddl: String,
    pub ace_count: u32,
    /// Every ACE is either SYSTEM or held by the process token that created the
    /// object, and none is a broad principal.
    pub only_trusted_principals: bool,
    /// The SDDL this process asked Windows to install (empty when unknown).
    pub sddl_requested: String,
}

impl DaclAudit {
    /// An audit placeholder for a transport that has no DACL at all (loopback
    /// TCP). The flags stay `false` and the reason lives in `acl_reason`.
    pub fn not_applicable(target: &str, current_user_sid: &str) -> Self {
        Self {
            target: target.to_string(),
            principals: Vec::new(),
            has_everyone: false,
            has_anonymous: false,
            has_authenticated_users: false,
            has_interactive: false,
            has_builtin_users: false,
            has_system: false,
            current_user_present: false,
            current_user_sid: current_user_sid.to_string(),
            raw_sddl: String::new(),
            ace_count: 0,
            only_trusted_principals: false,
            sddl_requested: String::new(),
        }
    }

    pub fn principals_json(&self) -> Value {
        Value::Array(
            self.principals
                .iter()
                .map(|p| {
                    json!({
                        "sid": p.sid,
                        "account": p.account,
                        "ace_type": p.ace_type,
                        "access_mask": format!("0x{:08x}", p.access_mask),
                        "in_current_token": p.in_current_token,
                        "is_broad_principal": p.is_broad,
                    })
                })
                .collect(),
        )
    }

    /// The machine-readable summary embedded in every verify payload.
    pub fn to_json(&self, transport: &str, enforceable: bool, reason: Option<&str>) -> Value {
        json!({
            "transport": transport,
            "enforceable": enforceable,
            "reason": reason,
            "target": self.target,
            "dacl_principals": self.principals_json(),
            "has_everyone": self.has_everyone,
            "has_anonymous": self.has_anonymous,
            "has_authenticated_users": self.has_authenticated_users,
            "has_builtin_users": self.has_builtin_users,
            "has_interactive": self.has_interactive,
            "has_system": self.has_system,
            "current_user_present": self.current_user_present,
            "raw_sddl": self.raw_sddl,
            "ace_count": self.ace_count,
            "only_trusted_principals": self.only_trusted_principals,
            "sddl_requested": self.sddl_requested,
        })
    }
}

fn audit_from(
    pacl: *mut ACL,
    current_user_sid: &str,
    target: &str,
    sd: *mut c_void,
) -> DaclAudit {
    let token_sids = current_token_sids();
    let mut principals = Vec::new();
    let mut ace_count = 0u32;
    if !pacl.is_null() {
        let mut info = ACL_SIZE_INFORMATION {
            AceCount: 0,
            AclBytesInUse: 0,
            AclBytesFree: 0,
        };
        // SAFETY: `pacl` is a kernel-owned ACL; this query is read-only.
        let ok = unsafe {
            GetAclInformation(
                pacl as *const ACL,
                (&mut info as *mut ACL_SIZE_INFORMATION).cast(),
                std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
                AclSizeInformation,
            )
        };
        if ok != 0 {
            ace_count = info.AceCount;
            for index in 0..info.AceCount {
                let mut ace_ptr: *mut c_void = ptr::null_mut();
                // SAFETY: index < AceCount.
                if unsafe { GetAce(pacl as *const ACL, index, &mut ace_ptr) } == 0
                    || ace_ptr.is_null()
                {
                    continue;
                }
                // SAFETY: `ace_ptr` points at a valid ACE inside the ACL.
                unsafe {
                    let header = &*(ace_ptr as *const AceHeader);
                    let ace_type = match header.ace_type {
                        ACCESS_ALLOWED_ACE_TYPE => "ACCESS_ALLOWED",
                        ACCESS_DENIED_ACE_TYPE => "ACCESS_DENIED",
                        other => {
                            principals.push(Principal {
                                sid: format!("ace_type_{other}"),
                                account: None,
                                ace_type: "OTHER".to_string(),
                                access_mask: 0,
                                in_current_token: false,
                                is_broad: true,
                            });
                            continue;
                        }
                    };
                    let mask = *((ace_ptr as *const u8).add(4) as *const u32);
                    let sid = (ace_ptr as *const u8).add(SID_OFFSET) as *mut c_void;
                    let sid_string =
                        sid_to_string(sid).unwrap_or_else(|| "unknown-sid".to_string());
                    let account = lookup_account(sid);
                    let is_broad = matches!(
                        sid_string.as_str(),
                        SID_EVERYONE | SID_ANONYMOUS | SID_AUTHENTICATED_USERS | SID_INTERACTIVE | SID_USERS
                    );
                    let in_current_token = sid_string == current_user_sid
                        || token_sids.iter().any(|held| held == &sid_string);
                    principals.push(Principal {
                        sid: sid_string,
                        account,
                        ace_type: ace_type.to_string(),
                        access_mask: mask,
                        in_current_token,
                        is_broad,
                    });
                }
            }
        }
    }

    let mut raw_sddl = String::new();
    if !sd.is_null() {
        let mut text_ptr: *mut u16 = ptr::null_mut();
        let mut text_len = 0u32;
        // SAFETY: `sd` is a valid descriptor; the API allocates `text_ptr`.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                sd,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut text_ptr,
                &mut text_len,
            )
        };
        if ok != 0 && !text_ptr.is_null() {
            raw_sddl = unsafe { from_wide(text_ptr) };
            unsafe { LocalFree(text_ptr as *mut c_void) };
        }
    }

    let has = |sid: &str| principals.iter().any(|p| p.sid == sid);
    let only_trusted_principals = !principals.is_empty()
        && principals
            .iter()
            .all(|p| p.sid == SID_SYSTEM || p.in_current_token)
        && !principals.iter().any(|p| p.is_broad);
    DaclAudit {
        target: target.to_string(),
        has_everyone: has(SID_EVERYONE),
        has_anonymous: has(SID_ANONYMOUS),
        has_authenticated_users: has(SID_AUTHENTICATED_USERS),
        has_interactive: has(SID_INTERACTIVE),
        has_builtin_users: has(SID_USERS),
        has_system: has(SID_SYSTEM),
        current_user_present: has(current_user_sid),
        current_user_sid: current_user_sid.to_string(),
        principals,
        raw_sddl,
        ace_count,
        only_trusted_principals,
        sddl_requested: String::new(),
    }
}

/// Read the DACL that is actually attached to a live kernel object handle.
///
/// # Safety
/// `handle` must be an open kernel-object handle with `READ_CONTROL` access.
pub unsafe fn audit_handle_dacl(handle: HANDLE, target: &str) -> Result<DaclAudit, String> {
    let current_sid = current_user_sid_string()?;
    let mut pacl: *mut ACL = ptr::null_mut();
    let mut psd: *mut c_void = ptr::null_mut();
    // SAFETY: valid handle; the returned SD is freed with LocalFree below.
    let rc = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut pacl,
            ptr::null_mut(),
            &mut psd,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!("GetSecurityInfo failed (win32={rc})"));
    }
    let audit = audit_from(pacl, &current_sid, target, psd);
    if !psd.is_null() {
        // SAFETY: allocated by GetSecurityInfo.
        unsafe { LocalFree(psd) };
    }
    Ok(audit)
}

/// Read the DACL of a filesystem object (AF_UNIX socket file, handshake file).
pub fn audit_path_dacl(path: &Path) -> Result<DaclAudit, String> {
    let current_sid = current_user_sid_string()?;
    let w = wide(&path.to_string_lossy());
    let mut pacl: *mut ACL = ptr::null_mut();
    let mut psd: *mut c_void = ptr::null_mut();
    // SAFETY: NUL-terminated path; out-params valid; SD freed with LocalFree.
    let rc = unsafe {
        GetNamedSecurityInfoW(
            w.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut pacl,
            ptr::null_mut(),
            &mut psd,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!("GetNamedSecurityInfoW failed (win32={rc})"));
    }
    let audit = audit_from(pacl, &current_sid, &path.to_string_lossy(), psd);
    if !psd.is_null() {
        unsafe { LocalFree(psd) };
    }
    Ok(audit)
}

/// Apply an explicit, protected DACL to an existing filesystem object.
pub fn set_path_dacl(path: &Path, sddl: &str) -> Result<(), String> {
    let sd = OwnedSecurityDescriptor::from_sddl(sddl)?;
    let w = wide(&path.to_string_lossy());
    // SAFETY: valid path and descriptor; the DACL outlives the call.
    let rc = unsafe {
        SetNamedSecurityInfoW(
            w.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            sd.dacl() as *const ACL,
            ptr::null_mut(),
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!("SetNamedSecurityInfoW failed (win32={rc})"));
    }
    Ok(())
}

/// Create a directory whose DACL is exactly SYSTEM + current user, and whose
/// children inherit it. Never relies on a default (inherited) ACL.
pub fn create_private_dir(path: &Path) -> Result<(), String> {
    let sid = current_user_sid_string()?;
    let sddl = sddl_for_current_user(&sid, true);
    let sd = OwnedSecurityDescriptor::from_sddl(&sddl)?;
    let attrs = sd.attributes();
    let w = wide(&path.to_string_lossy());
    // SAFETY: valid path + security attributes that outlive the call.
    let ok = unsafe { CreateDirectoryW(w.as_ptr(), &attrs) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        // ERROR_ALREADY_EXISTS (183): fall through and (re)apply the DACL.
        if err != 183 {
            return Err(format!(
                "CreateDirectoryW failed (win32={err}) path={}",
                path.display()
            ));
        }
        set_path_dacl(path, &sddl)?;
    }
    Ok(())
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateDirectoryW(path: *const u16, attrs: *const SECURITY_ATTRIBUTES) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sddl_grants_only_system_and_the_current_user() {
        let sid = current_user_sid_string().expect("current user SID");
        assert!(sid.starts_with("S-1-5-"), "unexpected SID shape: {sid}");
        let sddl = sddl_for_current_user(&sid, false);
        assert_eq!(sddl, format!("D:P(A;;FA;;;SY)(A;;FA;;;{sid})"));
        assert!(sddl.contains(&sid));
        assert!(sddl.contains(";;;SY)"));
        assert!(!sddl.contains("WD"), "Everyone (WD) must never appear");
        assert!(!sddl.contains("AN"), "Anonymous (AN) must never appear");
        assert!(
            !sddl.contains("(A;;FA;;;AU)"),
            "Authenticated Users must not appear"
        );
    }

    #[test]
    fn sddl_is_accepted_by_windows() {
        let sid = current_user_sid_string().expect("current user SID");
        let sddl = sddl_for_current_user(&sid, false);
        let sd = OwnedSecurityDescriptor::from_sddl(&sddl).expect("SDDL must convert");
        assert!(!sd.dacl().is_null(), "a real DACL must be present");
    }

    #[test]
    fn ac01_directory_dacl_audit_has_no_everyone_or_anonymous() {
        let sid = current_user_sid_string().expect("current user SID");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "maestro-ipc-spike-acl-{}-{stamp}",
            std::process::id()
        ));
        create_private_dir(&dir).expect("create private dir");
        let audit = audit_path_dacl(&dir).expect("audit dir dacl");
        assert!(!audit.has_everyone, "DACL leaked to Everyone: {audit:?}");
        assert!(!audit.has_anonymous, "DACL leaked to Anonymous: {audit:?}");
        assert!(
            !audit.has_authenticated_users,
            "DACL leaked to Authenticated Users: {audit:?}"
        );
        assert!(audit.has_system, "SYSTEM must stay in the DACL: {audit:?}");
        assert!(
            audit.current_user_present,
            "current user must be present: {audit:?}"
        );
        assert_eq!(
            audit.principals.len(),
            2,
            "exactly SY + one user ACE: {audit:?}"
        );
        assert!(
            audit.raw_sddl.contains(&sid),
            "raw SDDL: {}",
            audit.raw_sddl
        );
        // A child created inside inherits the restricted DACL.
        let child = dir.join("handshake.json");
        std::fs::write(&child, b"{}").expect("write child");
        let child_audit = audit_path_dacl(&child).expect("audit child dacl");
        assert!(!child_audit.has_everyone, "child DACL leaked: {child_audit:?}");
        assert!(
            child_audit.current_user_present,
            "child DACL: {child_audit:?}"
        );
        let _ = std::fs::remove_file(&child);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_sddl_is_rejected_with_a_message() {
        let err = match OwnedSecurityDescriptor::from_sddl("D:(A;;FA;;;NOT-A-SID)") {
            Ok(_) => panic!("an invalid SID must not convert"),
            Err(message) => message,
        };
        assert!(err.contains("ConvertStringSecurityDescriptor"), "{err}");
    }
}
