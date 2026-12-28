export const maestroTheme = {
  token: {
    colorPrimary: '#5269d5',
    colorInfo: '#5269d5',
    colorSuccess: '#22966b',
    colorWarning: '#bd8128',
    colorError: '#c85b5b',
    colorLink: '#596fca',
    colorText: '#202631',
    colorTextSecondary: '#77808e',
    colorTextTertiary: '#a2a9b4',
    colorBorder: '#e2e6ec',
    colorBorderSecondary: '#e8ebef',
    colorBgLayout: '#f6f7f9',
    borderRadius: 8,
    borderRadiusLG: 13,
    fontSize: 13,
    fontFamily:
      '-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif',
    controlHeight: 34,
    boxShadowSecondary: '0 8px 28px rgba(30, 42, 62, 0.06)',
  },
  components: {
    Layout: {
      siderBg: '#fbfcfd',
      headerBg: 'rgba(255, 255, 255, 0.9)',
      bodyBg: '#f6f7f9',
    },
    Menu: {
      itemBg: 'transparent',
      subMenuItemBg: 'transparent',
      itemColor: '#697382',
      itemHoverBg: '#f0f2f6',
      itemHoverColor: '#293241',
      itemSelectedBg: '#edf0ff',
      itemSelectedColor: '#435ac5',
      itemHeight: 36,
      itemMarginInline: 0,
      itemBorderRadius: 8,
      groupTitleColor: '#a1a8b2',
      groupTitleFontSize: 10,
      fontSize: 12.5,
      iconSize: 16,
      collapsedIconSize: 16,
    },
    Card: {
      paddingLG: 17,
      headerBg: 'transparent',
    },
    Tabs: {
      itemColor: '#7c8592',
      itemHoverColor: '#3d4a5d',
      itemSelectedColor: '#4f64c4',
      inkBarColor: '#596ed2',
      horizontalItemPadding: '10px 12px',
      horizontalItemGutter: 4,
      titleFontSize: 11.5,
    },
    Button: {
      primaryShadow: '0 2px 5px rgba(80, 104, 216, 0.16)',
      fontWeight: 500,
    },
    Progress: {
      defaultColor: '#6e80dc',
    },
    Modal: {
      borderRadiusLG: 15,
    },
    Tag: {
      defaultBg: '#f1f3f6',
      defaultColor: '#737e8c',
    },
  },
};

export default maestroTheme;
