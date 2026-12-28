import React from 'react';
import { Button, Card, Col, Row, Tabs } from 'antd';
import AppIcon from '../components/icons';
import { PageHeader, Person, SoftTag, StatCard } from '../components/ui';
import { useApp } from '../context';
import {
  COLLAB_INBOX,
  EMPLOYEES,
  ROOMS,
  statusColor,
  statusLabel,
} from '../data';

export default function Collab() {
  const { collabTab, setCollabTab, act } = useApp();

  const tabs = [
    { key: 'sessions', label: '我的会话' },
    { key: 'rooms', label: '团队协作室' },
    {
      key: 'inbox',
      label: (
        <span>
          待我处理 <span className="nav-count">3</span>
        </span>
      ),
    },
  ];

  return (
    <div>
      <PageHeader
        title="Agent 协作"
        desc="统一查看与 AI 员工的独立会话、团队协作空间，以及等待你处理的问题和交接。"
        actions={
          <>
            <Button onClick={() => act('roomSettings')}>协作设置</Button>
            <Button type="primary" onClick={() => act('newChat')}>
              ＋ 新建会话
            </Button>
          </>
        }
      />

      <Row gutter={[14, 14]} style={{ marginBottom: 14 }}>
        <Col xs={12} xl={6}>
          <StatCard label="活跃会话" value="06" foot="4 个执行会话 · 2 个咨询会话" icon="messages" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="参与员工" value="06" foot="分布在 4 个专业团队" icon="users" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="待处理问题" value="02" foot="需要补充信息或做出决策" icon="help" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="待确认交接" value="01" foot="等待接收方确认" icon="git" />
        </Col>
      </Row>

      <Tabs activeKey={collabTab} onChange={setCollabTab} items={tabs.map((tab) => ({ ...tab, children: null }))} />

      {collabTab === 'sessions' && <Sessions />}
      {collabTab === 'rooms' && <Rooms />}
      {collabTab === 'inbox' && <Inbox />}
    </div>
  );
}

function Sessions() {
  const { act } = useApp();
  return (
    <div>
      <div className="toolbar">
        <div>
          <div className="section-title">员工独立会话</div>
          <div className="section-sub">每个员工保留独立 Session；可按当前任务打开对应执行上下文。</div>
        </div>
        <Button onClick={() => act('newChat')}>＋ 新建咨询</Button>
      </div>

      <Row gutter={[14, 14]}>
        {EMPLOYEES.map((p) => (
          <Col xs={24} md={12} xl={12} key={p.id}>
            <Card styles={{ body: { padding: 17 } }}>
              <div className="between">
                <Person id={p.id} size={38} roleText={`${p.title} · ${p.team}`} />
                <SoftTag color={statusColor(p.status)}>{statusLabel(p.status)}</SoftTag>
              </div>
              <div className="divider" />
              <div className="tiny muted">当前工作</div>
              <div className="small" style={{ fontWeight: 600, marginTop: 4 }}>
                {p.task}
              </div>
              <div className="between" style={{ marginTop: 12 }}>
                <span className="tiny muted">
                  {p.cli} · {p.status === 'running' ? 'Session 运行中' : '可按需创建 Session'}
                </span>
                <Button onClick={() => act('openCollabChat', { employeeId: p.id })}>打开会话</Button>
              </div>
            </Card>
          </Col>
        ))}
      </Row>
    </div>
  );
}

function Rooms() {
  const { act } = useApp();
  return (
    <div>
      <div className="toolbar">
        <div>
          <div className="section-title">团队协作空间</div>
          <div className="section-sub">协作室承载共享讨论、问题、交接和决策；员工的底层执行会话保持独立。</div>
        </div>
        <Button onClick={() => act('roomSettings')}>协作空间设置</Button>
      </div>

      <Row gutter={[14, 14]}>
        {ROOMS.map((room) => (
          <Col xs={24} md={12} lg={8} key={room.name}>
            <Card styles={{ body: { padding: 17 } }}>
              <div className="between">
                <div className="stat-icon">
                  <AppIcon name="users" />
                </div>
                <SoftTag color={room.statusColor}>{room.status}</SoftTag>
              </div>
              <div style={{ fontSize: 13, fontWeight: 700, margin: '13px 0 6px' }}>{room.name}</div>
              <div className="small muted" style={{ lineHeight: 1.6, minHeight: 38 }}>
                {room.desc}
              </div>
              <div className="divider" />
              <div className="between">
                <span className="tiny muted">{room.members}</span>
                <span className="tiny muted">{room.note}</span>
              </div>
              <Button type="primary" block style={{ marginTop: 13 }} onClick={() => act('openGlobalRoom')}>
                进入协作室 <AppIcon name="arrow" />
              </Button>
            </Card>
          </Col>
        ))}
      </Row>
    </div>
  );
}

function Inbox() {
  const { act } = useApp();
  return (
    <Card styles={{ body: { padding: 17 } }}>
      <div className="between">
        <div>
          <div className="section-title">需要你处理的协作事项</div>
          <div className="section-sub">问题、决策与任务交接均保留来源员工、关联任务和处理记录。</div>
        </div>
        <SoftTag color="amber">3 项待处理</SoftTag>
      </div>
      <div style={{ marginTop: 10 }}>
        {COLLAB_INBOX.map((item) => (
          <div className="activity-item" key={item.title} style={{ alignItems: 'flex-start' }}>
            <div className="activity-symbol" style={{ background: item.bg }}>
              <AppIcon name={item.icon} />
            </div>
            <div className="activity-text">
              <b>{item.title}</b>
              <div style={{ marginTop: 4 }}>{item.body}</div>
              <div className="tiny muted" style={{ marginTop: 5 }}>
                {item.meta}
              </div>
            </div>
            <Button onClick={() => act(item.action)}>{item.label}</Button>
          </div>
        ))}
      </div>
    </Card>
  );
}
