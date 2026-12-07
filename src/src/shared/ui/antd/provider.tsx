import type { ComponentProps, JSX, ReactNode } from "react";
import { App as AntdApp, ConfigProvider } from "antd";
import zhCNBundle from "antd/locale/zh_CN.js";

import { maestroLightTheme } from "../../theme/index.js";

/**
 * antd ships `locale/zh_CN.js` as `module.exports = require("../lib/locale/zh_CN")`,
 * so the Locale lives on the *named* `default` export of a CJS module.
 *
 * The two consumers disagree about what a default import yields:
 *   - Vite/Rollup applies `__esModule` interop and hands back the Locale itself;
 *   - Node's native ESM returns `module.exports`, i.e. `{ __esModule, default }`.
 * Resolving both shapes at runtime is the only form that renders correctly in the
 * shipped bundle *and* in the Node component tests; picking one statically would
 * type-check in one toolchain and hand ConfigProvider a wrapper in the other.
 */
type LocaleValue = NonNullable<ComponentProps<typeof ConfigProvider>["locale"]>;

function resolveLocale(value: unknown): LocaleValue {
  if (typeof value === "object" && value !== null && "default" in value) {
    return (value as { readonly default: LocaleValue }).default;
  }
  return value as LocaleValue;
}

const zhCN = resolveLocale(zhCNBundle);

export interface MaestroProviderProps {
  readonly children: ReactNode;
}

/**
 * The single place the design system is installed (docs/28 §3).
 *
 * Wrapping `AntdApp` gives `message`/`notification`/`modal` a context that
 * inherits the Maestro theme, so features never mount their own providers.
 */
export function MaestroProvider({ children }: MaestroProviderProps): JSX.Element {
  return (
    <ConfigProvider locale={zhCN} theme={maestroLightTheme} componentSize="middle">
      <AntdApp>{children}</AntdApp>
    </ConfigProvider>
  );
}
