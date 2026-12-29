import { useRef } from "react";
import type { CSSProperties, JSX, PointerEvent as ReactPointerEvent, KeyboardEvent as ReactKeyboardEvent } from "react";
import { Layout } from "@maestro/ui";

import {
  COLLAPSED_SIDER_WIDTH,
  type LayoutState,
} from "../features/navigation/layout.js";

export interface MultiPanelShellProps {
  readonly layout: LayoutState;
  readonly onLayoutChange: (patch: Partial<LayoutState>) => void;
  readonly sidebar: JSX.Element;
  readonly topbar: JSX.Element;
  readonly inspector: JSX.Element;
  readonly children: JSX.Element;
}

interface ResizeHandleProps {
  readonly label: string;
  readonly startWidth: number;
  readonly invert?: boolean;
  readonly onWidth: (width: number) => void;
}

function ResizeHandle({ label, startWidth, invert = false, onWidth }: ResizeHandleProps): JSX.Element {
  const drag = useRef<{ x: number; width: number } | null>(null);
  const sign = invert ? -1 : 1;

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: event.clientX, width: startWidth };
  };
  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const origin = drag.current;
    if (origin === null) return;
    onWidth(origin.width + sign * (event.clientX - origin.x));
  };
  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    drag.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };
  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const step = event.key === "ArrowRight" ? 16 : -16;
    onWidth(startWidth + sign * step);
  };

  return (
    <div
      className="maestro-resizer"
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onKeyDown={onKeyDown}
    />
  );
}

/**
 * Multi-panel application shell: collapsible/resizable left navigation, top
 * toolbar, main workspace and toggleable/resizable right detail panel.
 * Geometry lives in `layout` and is persisted by the caller.
 */
export function MultiPanelShell({
  layout,
  onLayoutChange,
  sidebar,
  topbar,
  inspector,
  children,
}: MultiPanelShellProps): JSX.Element {
  const effectiveSiderWidth = layout.siderCollapsed ? COLLAPSED_SIDER_WIDTH : layout.siderWidth;
  const shellStyle = {
    "--maestro-sider-width": `${effectiveSiderWidth}px`,
    "--maestro-inspector-width": `${layout.inspectorWidth}px`,
  } as CSSProperties;

  return (
    <Layout className="maestro-shell" style={shellStyle}>
      <Layout.Sider
        width={effectiveSiderWidth}
        collapsed={layout.siderCollapsed}
        collapsedWidth={COLLAPSED_SIDER_WIDTH}
        trigger={null}
        theme="light"
        className="maestro-sider"
      >
        {sidebar}
      </Layout.Sider>
      {layout.siderCollapsed ? null : (
        <ResizeHandle
          label="调整导航栏宽度"
          startWidth={layout.siderWidth}
          onWidth={(width) => onLayoutChange({ siderWidth: width })}
        />
      )}
      <Layout className="maestro-main">
        {topbar}
        <Layout className="maestro-body">
          <Layout.Content className="maestro-content">{children}</Layout.Content>
          {layout.inspectorOpen ? (
            <>
              <ResizeHandle
                label="调整详情面板宽度"
                startWidth={layout.inspectorWidth}
                invert
                onWidth={(width) => onLayoutChange({ inspectorWidth: width })}
              />
              <Layout.Sider
                width={layout.inspectorWidth}
                theme="light"
                className="maestro-inspector"
              >
                {inspector}
              </Layout.Sider>
            </>
          ) : null}
        </Layout>
      </Layout>
    </Layout>
  );
}
