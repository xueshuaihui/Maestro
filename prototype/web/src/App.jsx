import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Avatar,
  Badge,
  Breadcrumb,
  Button,
  Drawer,
  Grid,
  Layout,
  Menu,
  Space,
  App as AntdApp,
} from 'antd';
import { BellOutlined, MenuOutlined, PlusOutlined } from '@ant-design/icons';
import { AppContext } from './context';
import AppIcon from './components/icons';
import CommandPalette from './components/CommandPalette';
import ModalHost from './components/ModalHost';
import { PAGE_NAMES, TASKS, NODES, ROOM_FEED, findEmployee } from './data';
import Overview from './pages/Overview';
import Work from './pages/Work';
import Collab from './pages/Collab';
import Org from './pages/Org';
import WorkflowCenter from './pages/WorkflowCenter';
import Knowledge from './pages/Knowledge';
import Runtime from './pages/Runtime';
import Quality from './pages/Quality';

const { Sider, Header, Content } = Layout;

const NAV_GROUPS = [
  {
    label: 'WORKSPACE',
    items: [
      { key: 'overview', icon: 'dashboard', label: '组织总览' },
      { key: 'work', icon: 'briefcase', label: '工作与项目', count: 8 },
      { key: 'collab', icon: 'messages', label: 'Agent 协作', count: 3 },
    ],
  },
  {
    label: 'ORGANIZATION',
    items: [
      { key: 'org', icon: 'network', label: 'AI 组织' },
      { key: 'workflow', icon: 'workflow', label: '工作流中心' },
      { key: 'knowledge', icon: 'book', label: '知识中心' },
    ],
  },
  {
    label: 'INFRASTRUCTURE',
    items: [
      { key: 'runtime', icon: 'cpu', label: '执行环境' },
      { key: 'quality', icon: 'shield', label: '质量与治理' },
    ],
  },
];

function navItemLabel(item) {
  if (!item.count) return item.label;
  return (
    <span style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%', gap: 8 }}>
      <span>{item.label}</span>
      <span className="nav-count">{item.count}</span>
    </span>
  );
}

export default function App() {
  const { message } = AntdApp.useApp();
  const screens = Grid.useBreakpoint();
  const isMobile = screens.lg === false;

  const [page, setPage] = useState('overview');
  const [workTab, setWorkTab] = useState('overview');
  const [collabTab, setCollabTab] = useState('sessions');
  const [orgTab, setOrgTab] = useState('structure');
  const [wfTab, setWfTab] = useState('templates');
  const [workflowMode, setWorkflowMode] = useState('run');
  const [selectedNode, setSelectedNode] = useState('n3');
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [chatEmployee, setChatEmployee] = useState('arch');
  const [tasks, setTasks] = useState(TASKS);
  const [nodes, setNodes] = useState(NODES);
  const [extraChats, setExtraChats] = useState({});
  const [roomFeed, setRoomFeed] = useState(ROOM_FEED);
  const [zoom, setZoom] = useState(1);
  const [modal, setModal] = useState(null);
  const [searchOpen, setSearchOpen] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);

  const contentRef = useRef(null);

  const toast = useCallback(
    (content) => {
      message.open({ content, duration: 2.6 });
    },
    [message]
  );

  const navigate = useCallback((nextPage) => {
    setPage(nextPage);
    setMobileOpen(false);
    if (contentRef.current) contentRef.current.scrollTop = 0;
  }, []);

  const closeModal = useCallback(() => setModal(null), []);
  const openModal = useCallback((payload) => setModal(payload), []);

  const act = useCallback(
    (name, payload = {}) => {
      switch (name) {
        case 'startFromPrompt': {
          openModal({ type: 'newWork', prefill: (payload.value || '').trim() });
          break;
        }
        case 'createWork': {
          const title = (payload.title || '').trim();
          if (!title) {
            toast('请先填写工作目标');
            return;
          }
          closeModal();
          setPage('work');
          setWorkTab('overview');
          toast('工作项已创建，进入需求规划');
          break;
        }
        case 'addTask': {
          openModal({ type: 'addTask' });
          break;
        }
        case 'taskDetail': {
          openModal({ type: 'taskDetail', taskId: payload.taskId });
          break;
        }
        case 'employee': {
          openModal({ type: 'employee', employeeId: payload.employeeId });
          break;
        }
        case 'createTask': {
          const title = (payload.title || '').trim();
          if (!title) {
            toast('请输入任务名称');
            return;
          }
          setTasks((prev) => [
            ...prev,
            {
              id: 'MA-' + (30 + prev.length),
              title,
              desc: payload.desc || '新建任务',
              status: payload.status,
              priority: '中',
              owner: payload.owner,
              tags: ['新任务'],
            },
          ]);
          closeModal();
          toast('任务已添加到看板');
          break;
        }
        case 'closeModal': {
          closeModal();
          break;
        }
        case 'approve': {
          openModal({ type: 'approve' });
          break;
        }
        case 'approveDone': {
          closeModal();
          toast('审批已记录，相关工作流将收到决策事件');
          break;
        }
        case 'share': {
          toast('协作成员面板已准备');
          break;
        }
        case 'workActions': {
          openModal({ type: 'workActions' });
          break;
        }
        case 'duplicateWork': {
          closeModal();
          toast('已创建工作项副本草稿');
          break;
        }
        case 'archiveWork': {
          closeModal();
          toast('工作项已归档（原型操作）');
          break;
        }
        case 'exportWork': {
          closeModal();
          toast('工作记录导出已加入队列（原型）');
          break;
        }
        case 'refresh': {
          toast('状态已刷新');
          break;
        }
        case 'addNode': {
          const id = 'n' + (nodes.length + 1);
          setNodes((prev) => [
            ...prev,
            {
              id,
              name: '新执行节点',
              type: 'Agent Task',
              owner: 'arch',
              status: 'waiting',
              x: 25,
              y: 65,
              desc: '配置新的工作步骤。',
              output: '待定义产物',
              detail: '请定义节点的输入、输出、执行角色和验收标准。',
            },
          ]);
          setSelectedNode(id);
          setInspectorOpen(true);
          toast('已添加节点，可在右侧配置');
          break;
        }
        case 'runWorkflow': {
          toast(workflowMode === 'run' ? '已打开运行实例详情' : '工作流模板已保存');
          break;
        }
        case 'fitCanvas': {
          toast('画布已适应窗口');
          break;
        }
        case 'zoomIn': {
          setZoom(1.05);
          break;
        }
        case 'zoomOut': {
          setZoom(0.95);
          break;
        }
        case 'closeInspector': {
          setInspectorOpen(false);
          toast('属性面板已收起');
          break;
        }
        case 'openNodeChat': {
          const node = nodes.find((n) => n.id === selectedNode);
          setChatEmployee(node?.owner || 'arch');
          setWorkTab('chat');
          break;
        }
        case 'nodeArtifacts': {
          setWorkTab('artifacts');
          break;
        }
        case 'editNode': {
          openModal({ type: 'editNode' });
          break;
        }
        case 'saveNode': {
          setNodes((prev) =>
            prev.map((n) =>
              n.id === selectedNode ? { ...n, name: payload.name, detail: payload.detail } : n
            )
          );
          closeModal();
          toast('节点配置已保存');
          break;
        }
        case 'sendChat': {
          const text = (payload.text || '').trim();
          if (!text) return;
          const time = new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' });
          const employeeId = chatEmployee;
          setExtraChats((prev) => ({
            ...prev,
            [employeeId]: [...(prev[employeeId] || []), { who: 'mine', name: '你', text, time }],
          }));
          toast('消息已发送给当前员工');
          setTimeout(() => {
            setExtraChats((prev) => ({
              ...prev,
              [employeeId]: [
                ...(prev[employeeId] || []),
                {
                  who: 'agent',
                  name: findEmployee(employeeId).name,
                  text: '收到。我会结合当前工作项、已有决策和相关产物处理这项要求，并将结果同步到工作记录。',
                  time: new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' }),
                },
              ],
            }));
          }, 700);
          break;
        }
        case 'newChat': {
          toast('已创建新的独立咨询会话');
          break;
        }
        case 'logs': {
          toast('执行日志面板已打开（示意）');
          break;
        }
        case 'chatMore': {
          toast('会话操作：重命名、导出、归档');
          break;
        }
        case 'pauseSession': {
          toast('暂停请求已发送给 Runtime');
          break;
        }
        case 'handoff': {
          openModal({ type: 'handoff' });
          break;
        }
        case 'handoffDone': {
          closeModal();
          toast('已创建结构化交接记录');
          break;
        }
        case 'sendRoom': {
          const text = (payload.text || '').trim();
          if (!text) return;
          setRoomFeed((prev) => [
            ...prev,
            {
              id: 'r' + (prev.length + 1),
              who: '你 · 组织所有者',
              initial: 'XS',
              color: 'owner',
              time: '刚刚',
              tag: '讨论消息',
              tagColor: 'blue',
              text,
              actions: [],
            },
          ]);
          toast('消息已发布到团队协作时间线');
          break;
        }
        case 'replyQuestion': {
          openModal({ type: 'reply' });
          break;
        }
        case 'replyDone': {
          closeModal();
          toast('答复已发布并记录到协作历史');
          break;
        }
        case 'delegate': {
          closeModal();
          toast('问题已转交研发负责人');
          break;
        }
        case 'roomSettings': {
          toast('协作室成员、消息范围和通知策略');
          break;
        }
        case 'roomFilter': {
          toast('协作时间线筛选');
          break;
        }
        case 'viewArtifact':
        case 'previewArtifact': {
          openModal({ type: 'artifact' });
          break;
        }
        case 'viewDecision': {
          toast('已打开决策记录：资源树按需加载');
          break;
        }
        case 'openNode': {
          setWorkTab('workflow');
          break;
        }
        case 'addTeam': {
          toast('新建团队配置已打开（原型）');
          break;
        }
        case 'team': {
          toast(`${payload.name}：查看团队职责、成员和工作流配置`);
          break;
        }
        case 'addEmployee': {
          openModal({ type: 'addEmployee' });
          break;
        }
        case 'openCollabChat': {
          setChatEmployee(payload.employeeId || 'arch');
          setPage('work');
          setWorkTab('chat');
          break;
        }
        case 'openGlobalRoom': {
          setPage('work');
          setWorkTab('room');
          break;
        }
        case 'chatEmployee':
        case 'openTaskChat': {
          setChatEmployee(payload.owner || 'arch');
          closeModal();
          setPage('work');
          setWorkTab('chat');
          break;
        }
        case 'assignEmployee': {
          closeModal();
          toast('已打开执行分配流程；CLI 将在具体任务分配时选择');
          break;
        }
        case 'useTemplate': {
          closeModal();
          setPage('work');
          setWorkTab('workflow');
          toast('已将模板载入当前工作项的执行视图');
          break;
        }
        case 'newWorkflow': {
          toast('新建工作流设计器已打开');
          break;
        }
        case 'importWorkflow': {
          toast('选择本地工作流定义文件');
          break;
        }
        case 'viewRun': {
          toast('已打开工作流执行记录');
          break;
        }
        case 'scanRuntime': {
          toast('扫描完成：发现 4 个 CLI，3 个已验证');
          break;
        }
        case 'addRuntime': {
          toast('设备配对流程已启动');
          break;
        }
        case 'addCli': {
          toast('可注册可执行文件路径和专用 Adapter');
          break;
        }
        case 'capability': {
          openModal({ type: 'capability' });
          break;
        }
        case 'deviceDetail': {
          toast('设备详情：心跳、资源、并发和客户端');
          break;
        }
        case 'newKnowledge': {
          toast('知识创建面板已打开');
          break;
        }
        case 'qualitySettings': {
          toast('质量门禁和审批策略设置');
          break;
        }
        case 'uploadArtifact': {
          toast('选择要关联到当前工作项的文件');
          break;
        }
        default:
          toast('该交互为原型示意，后续可连接真实服务');
      }
    },
    [nodes, selectedNode, workflowMode, chatEmployee, closeModal, openModal, toast]
  );

  useEffect(() => {
    const onKeyDown = (event) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setSearchOpen(true);
      }
      if (event.key === 'Escape') {
        setModal(null);
        setSearchOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const menuItems = useMemo(
    () =>
      NAV_GROUPS.map((group) => ({
        type: 'group',
        label: group.label,
        children: group.items.map((item) => ({
          key: item.key,
          icon: <AppIcon name={item.icon} />,
          label: navItemLabel(item),
        })),
      })),
    []
  );

  const navMenu = (
    <Menu
      mode="inline"
      selectedKeys={[page]}
      items={menuItems}
      onClick={({ key }) => navigate(key)}
      style={{ borderInlineEnd: 'none', background: 'transparent' }}
    />
  );

  const sidebar = (
    <div className="sider-inner">
      <div className="brand">
        <div className="brand-mark">M</div>
        <div>
          <div className="brand-name">Maestro</div>
          <div className="brand-sub">AI SOFTWARE ORGANIZATION</div>
        </div>
      </div>
      <div className="org-switch">
        <div className="org-avatar">MS</div>
        <div className="org-meta">
          <b>Maestro Studio</b>
          <span>本地组织 · 管理员</span>
        </div>
        <span style={{ color: '#9aa2ae' }}>⌄</span>
      </div>
      <div className="nav-scroll">{navMenu}</div>
      <div className="sider-bottom">
        <div className="runtime-mini">
          <span className="dot" />
          <span>本地执行环境正常</span>
          <span style={{ marginLeft: 'auto' }}>2 / 2</span>
        </div>
        <div className="user-row">
          <Avatar className="user-avatar">XS</Avatar>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div style={{ fontSize: 11, fontWeight: 650 }}>Sheldon Xue</div>
            <div className="tiny muted">组织所有者</div>
          </div>
          <span className="muted">···</span>
        </div>
      </div>
    </div>
  );

  const ctx = {
    page,
    navigate,
    workTab,
    setWorkTab,
    collabTab,
    setCollabTab,
    orgTab,
    setOrgTab,
    wfTab,
    setWfTab,
    workflowMode,
    setWorkflowMode,
    selectedNode,
    setSelectedNode,
    inspectorOpen,
    setInspectorOpen,
    chatEmployee,
    setChatEmployee,
    tasks,
    setTasks,
    nodes,
    setNodes,
    extraChats,
    setExtraChats,
    roomFeed,
    setRoomFeed,
    zoom,
    setZoom,
    toast,
    act,
    modal,
    openModal,
    closeModal,
    setSearchOpen,
  };

  const renderPage = () => {
    switch (page) {
      case 'work':
        return <Work />;
      case 'collab':
        return <Collab />;
      case 'org':
        return <Org />;
      case 'workflow':
        return <WorkflowCenter />;
      case 'knowledge':
        return <Knowledge />;
      case 'runtime':
        return <Runtime />;
      case 'quality':
        return <Quality />;
      case 'overview':
      default:
        return <Overview />;
    }
  };

  return (
    <AppContext.Provider value={ctx}>
      <Layout className="app-shell" hasSider={!isMobile}>
        {!isMobile && (
          <Sider width={screens.xl ? 248 : 220} className="app-sider" theme="light">
            {sidebar}
          </Sider>
        )}
        <Layout style={{ minWidth: 0 }}>
          <Header className="topbar">
            <div style={{ display: 'flex', alignItems: 'center', gap: 12, minWidth: 0 }}>
              {isMobile && (
                <Button type="text" icon={<MenuOutlined />} onClick={() => setMobileOpen(true)} aria-label="打开导航" />
              )}
              <Breadcrumb
                items={[{ title: 'Maestro' }, { title: <span className="crumb-current">{PAGE_NAMES[page] || '工作空间'}</span> }]}
              />
            </div>
            <Space size={9} className="top-actions">
              <button type="button" className="search-trigger" aria-label="搜索" onClick={() => setSearchOpen(true)}>
                <AppIcon name="search" />
                <span className="search-label">搜索项目、任务、员工...</span>
                <kbd>⌘ K</kbd>
              </button>
              <button
                type="button"
                className="icon-btn"
                aria-label="通知"
                onClick={() => toast('你有 3 项待处理事项：需求确认、技术决策和权限授权')}
              >
                <BellOutlined />
                <i className="notification-dot" />
              </button>
              <Button
                type="primary"
                icon={<PlusOutlined />}
                aria-label="新建工作"
                onClick={() => openModal({ type: 'newWork', prefill: '' })}
              >
                <span className="new-work-label">新建工作</span>
              </Button>
              <Avatar className="user-avatar">XS</Avatar>
            </Space>
          </Header>
          <Content className="content-scroll" ref={contentRef}>
            <div className="page">{renderPage()}</div>
          </Content>
        </Layout>
      </Layout>

      <Drawer
        title={<span style={{ fontSize: 14, fontWeight: 650 }}>导航</span>}
        placement="left"
        width={260}
        open={mobileOpen}
        onClose={() => setMobileOpen(false)}
        styles={{ body: { padding: 0, background: '#fbfcfd' } }}
      >
        {sidebar}
      </Drawer>

      <CommandPalette open={searchOpen} onClose={() => setSearchOpen(false)} onNavigate={navigate} />
      <ModalHost />
    </AppContext.Provider>
  );
}
