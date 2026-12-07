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

/** Static feedback APIs; used through the provider-scoped instances. */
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
