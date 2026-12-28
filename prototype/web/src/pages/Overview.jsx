import React, { useState } from 'react';
import { Button, Card, Col, Input, Progress, Row, Typography } from 'antd';
import AppIcon from '../components/icons';
import { PageHeader, StatCard, SoftTag, SectionHead, Person } from '../components/ui';
import { useApp } from '../context';
import { ATTENTION_ITEMS, EMPLOYEES, OVERVIEW_ACTIVITIES, PROJECTS, findEmployee } from '../data';

const { Title, Paragraph } = Typography;

export default function Overview() {
  const { act, navigate } = useApp();
  const [prompt, setPrompt] = useState('');

  const workerIds = ['arch', 'fe', 'be', 'qa'];

  return (
    <div>
      <PageHeader
        title="组织总览"
        desc="查看 AI 组织正在推进的工作、员工状态与需要你决策的事项。"
        actions={
          <Button icon={<AppIcon name="activity" />} onClick={() => act('refresh')}>
            刷新状态
          </Button>
        }
      />

      <section className="hero">
        <div className="hero-copy">
          <div className="hero-eyebrow">YOUR AI ORGANIZATION</div>
          <Title level={2} style={{ fontSize: 21, letterSpacing: '-0.6px', margin: '0 0 7px' }}>
            让组织把想法变成可交付的软件。
          </Title>
          <Paragraph style={{ fontSize: 12, color: '#737e94', margin: '0 0 17px', lineHeight: 1.7 }}>
            描述一个产品想法、功能需求或需要解决的问题。Maestro 将协助你澄清目标、组织团队、规划流程并执行交付。
          </Paragraph>
          <div className="hero-input">
            <Input
              variant="borderless"
              placeholder="例如：为现有系统增加多租户权限管理……"
              value={prompt}
              onChange={(e) => setPrompt(e.target.value)}
              style={{ flex: 1, fontSize: 11.5 }}
            />
            <Button type="primary" onClick={() => act('startFromPrompt', { value: prompt })}>
              开始规划 <AppIcon name="arrow" />
            </Button>
          </div>
        </div>
        <div className="hero-side">
          <div className="between">
            <span className="sub">组织执行健康度</span>
            <SoftTag color="green">正常</SoftTag>
          </div>
          <div className="big">
            92<span style={{ fontSize: 12, color: '#8992a2' }}> / 100</span>
          </div>
          <div className="sub">2 台执行设备在线 · 3 个 Agent 正在工作</div>
          <Progress percent={92} showInfo={false} strokeColor="#48a482" trailColor="#edf0f3" style={{ marginTop: 12 }} size="small" />
        </div>
      </section>

      <Row gutter={[14, 14]} style={{ marginBottom: 16 }}>
        <Col xs={12} xl={6}>
          <StatCard label="正在执行" value="08" foot="分布在 3 个项目中" icon="activity" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="等待处理" value="03" foot="需要补充信息或审批" icon="clock" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="活跃 AI 员工" value="06" foot="4 名执行中 · 2 名空闲" icon="bot" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="本周已交付" value="12" foot="较上周增加 3 项" icon="check" />
        </Col>
      </Row>

      <Row gutter={[14, 14]}>
        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <SectionHead
              title="项目执行概况"
              sub="重点项目的当前进度与风险"
              extra={
                <Button type="link" className="link-btn" onClick={() => navigate('work')}>
                  查看全部项目 →
                </Button>
              }
            />
            <div style={{ marginTop: 6 }}>
              {PROJECTS.map((project) => (
                <div className="project-row" key={project.name}>
                  <div>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                      <b style={{ fontSize: 11 }}>{project.name}</b>
                      <SoftTag color={project.statusColor}>{project.status}</SoftTag>
                    </div>
                    <div className="tiny muted" style={{ marginTop: 4 }}>
                      {project.sub}
                    </div>
                  </div>
                  <div>
                    <Progress percent={project.percent} showInfo={false} size="small" strokeColor={project.bar} trailColor="#edf0f3" />
                    <div className="tiny muted" style={{ marginTop: 5 }}>
                      整体执行进度
                    </div>
                  </div>
                  <b style={{ fontSize: 12 }}>{project.percent}%</b>
                  <span className="tiny muted">{project.members}</span>
                </div>
              ))}
            </div>
          </Card>
        </Col>

        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <SectionHead
              title="组织实时动态"
              sub="Agent 与工作项的最新活动"
              extra={
                <Button type="link" className="link-btn" onClick={() => navigate('collab')}>
                  打开协作室 →
                </Button>
              }
            />
            <div style={{ marginTop: 8 }}>
              {OVERVIEW_ACTIVITIES.map((item) => (
                <div className="activity-item" key={item.title}>
                  <div className="activity-symbol">
                    <AppIcon name={item.icon} />
                  </div>
                  <div className="activity-text">
                    <b>{item.title}</b>
                    <div className="tiny muted">{item.sub}</div>
                  </div>
                  <span className="activity-time">{item.time}</span>
                </div>
              ))}
            </div>
          </Card>
        </Col>
      </Row>

      <Row gutter={[14, 14]} style={{ marginTop: 14 }}>
        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <SectionHead title="需要你关注" sub="需要人类参与的决策与审批" extra={<SoftTag color="amber">3 项</SoftTag>} />
            <div>
              {ATTENTION_ITEMS.map((item) => (
                <div className="activity-item" key={item.title}>
                  <div
                    className="activity-symbol"
                    style={item.icon === 'alert' ? { background: '#fff5e6', color: '#b98437' } : undefined}
                  >
                    {item.icon === 'alert' ? '!' : <AppIcon name={item.icon} />}
                  </div>
                  <div className="activity-text">
                    <b>{item.title}</b>
                    <div className="tiny muted">{item.sub}</div>
                  </div>
                  <Button
                    size="small"
                    onClick={() => (item.action === 'navigate' ? navigate(item.page) : act(item.action))}
                  >
                    {item.label}
                  </Button>
                </div>
              ))}
            </div>
          </Card>
        </Col>

        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <SectionHead
              title="AI 员工工作状态"
              sub="当前组织中的专业执行成员"
              extra={
                <Button type="link" className="link-btn" onClick={() => navigate('org')}>
                  查看组织 →
                </Button>
              }
            />
            <div style={{ display: 'grid', gap: 12, marginTop: 13 }}>
              {workerIds.map((id) => {
                const p = findEmployee(id);
                const isRunning = p.status === 'running';
                const isWaiting = p.status === 'waiting';
                return (
                  <div className="between" key={id}>
                    <Person id={id} />
                    <SoftTag color={isRunning ? 'green' : isWaiting ? 'amber' : ''}>
                      {isRunning ? '执行中' : isWaiting ? '等待中' : '空闲'}
                    </SoftTag>
                  </div>
                );
              })}
            </div>
          </Card>
        </Col>
      </Row>
    </div>
  );
}
