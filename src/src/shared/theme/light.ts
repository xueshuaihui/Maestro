/**
 * antd ThemeConfig for the Maestro light workbench.
 *
 * Business code never touches this object directly: the only supported path is
 * `<MaestroProvider>` from `@maestro/ui`. Component-level overrides stay here so
 * a page cannot drift the visual baseline.
 */

import type { ThemeConfig } from "antd";

import { maestroColor, maestroSpacing, maestroThemeToken } from "./tokens.js";

export const maestroLightTheme: ThemeConfig = {
  token: { ...maestroThemeToken },
  components: {
    Layout: {
      bodyBg: maestroColor.bgLayout,
      headerBg: maestroColor.bgContainer,
      siderBg: maestroColor.bgContainer,
      headerHeight: 56,
    },
    Menu: {
      itemSelectedBg: maestroColor.primarySoft,
      itemSelectedColor: maestroColor.primary,
      itemHeight: 36,
    },
    Card: {
      paddingLG: maestroSpacing.md,
    },
    Table: {
      headerBg: maestroColor.bgSubtle,
      headerSplitColor: "transparent",
    },
  },
};
