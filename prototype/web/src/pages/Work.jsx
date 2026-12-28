import React from 'react';
import { Button, Tabs, Typography } from 'antd';
import AppIcon from '../components/icons';
import { SoftTag } from '../components/ui';
import { useApp } from '../context';
import WorkOverview from './work/WorkOverview';
import Board from './work/Board';
import WorkflowCanvas from './work/WorkflowCanvas';
import Room from './work/Room';
import Chat from './work/Chat';
import Artifacts from './work/Artifacts';

const { Title } = Typography;

const TABS = [
  { key: 'overview', label: '概览' },
  { key: 'board', label: '任务看板' },
  { key: 'workflow', label: '工作流' },
  { key: 'room', label: '协作室' },
  { key: 'chat', label: 'Agent 会话' },
  { key: 'artifacts', label: '交付成果' },
];

export default function Work() {
  const { workTab, setWorkTab, act } = useApp();

  return (
    <div>
      <div className="work-head">
        <div style={{ minWidth: 0, flex: 1 }}>
          <div className="eyebrow">PROJECT / MAESTRO</div>
          <Title level={3} className="work-title">
            实现组织权限管理系统
          </Title>
          <div className="work-meta">
            <SoftTag color="green">执行中</SoftTag>
            <span className="tiny muted">MA-2026-014</span>
            <span className="tiny muted">·</span>
            <span className="tiny muted">Maestro 产品研发</span>
            <span className="tiny muted">·</span>
            <span className="tiny muted">更新于 3 分钟前</span>
          </div>
        </div>
        <div className="head-actions">
          <Button icon={<AppIcon name="users" />} onClick={() => act('share')}>
            协作成员
          </Button>
          <Button type="primary" onClick={() => act('workActions')}>
            ··· 工作项操作
          </Button>
        </div>
      </div>

      <Tabs
        className="work-tabs"
        activeKey={workTab}
        onChange={setWorkTab}
        items={TABS.map((tab) => ({ key: tab.key, label: tab.label, children: renderTab(tab.key) }))}
      />
    </div>
  );
}

function renderTab(key) {
  switch (key) {
    case 'board':
      return <Board />;
    case 'workflow':
      return <WorkflowCanvas />;
    case 'room':
      return <Room />;
    case 'chat':
      return <Chat />;
    case 'artifacts':
      return <Artifacts />;
    case 'overview':
    default:
      return <WorkOverview />;
  }
}
