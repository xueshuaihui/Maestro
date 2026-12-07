/**
 * The antd surface of `@maestro/ui`.
 *
 * This module is the **only** place feature code may obtain a base control from.
 * It re-exports an explicit whitelist from docs/28 §2 rather than `export *`, so a
 * component cannot be reached here until someone deliberately adds it — which is
 * what makes AC-01 auditable.
 */

export {
  Alert,
  Badge,
  Breadcrumb,
  Button,
  Card,
  Checkbox,
  DatePicker,
  Drawer,
  Dropdown,
  Empty,
  Form,
  Input,
  Layout,
  Menu,
  Modal,
  Popconfirm,
  Progress,
  Radio,
  Result,
  Select,
  Skeleton,
  Space,
  Spin,
  Switch,
  Table,
  Tabs,
  Tag,
  Tooltip,
  Tree,
  Typography,
} from "antd";

export type { TableColumnsType, ThemeConfig } from "antd";

/**
 * Feedback APIs. These exports exist because `BASE_COMPONENT_INVENTORY` lists
 * Message and Notification as base controls (docs/28 §2), and AC-01 requires
 * every listed control to be reachable through `@maestro/ui`.
 *
 * Do not call the static `message` / `notification` singletons directly: they are
 * rendered outside `ConfigProvider`, so they lose the Maestro theme and the zh_CN
 * locale. Inside a component use `AntdApp.useApp()` instead — that returns the
 * provider-scoped instances.
 */
export { App as AntdApp, message, notification } from "antd";

export {
  CheckCircleOutlined,
  CloseCircleOutlined,
  ExclamationCircleOutlined,
  InfoCircleOutlined,
  LoadingOutlined,
  MinusCircleOutlined,
  StopOutlined,
  SyncOutlined,
  WarningOutlined,
} from "@ant-design/icons";
