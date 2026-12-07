/**
 * `@maestro/ui/antd` — the only supported source of base controls.
 *
 * `surface.ts` holds the explicit whitelist from docs/28 §2; `provider.tsx` owns
 * the ConfigProvider/theme/locale installation. Feature code must not import
 * `antd` directly — `surface.test.ts` fails the build if it does.
 */

export * from "./surface.js";
export { MaestroProvider, type MaestroProviderProps } from "./provider.js";
