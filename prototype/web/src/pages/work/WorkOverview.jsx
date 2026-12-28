import React from 'react';
import { Button, Card, Col, Row } from 'antd';
import AppIcon from '../../components/icons';
import { Person, SectionHead, SoftTag, StatCard } from '../../components/ui';
import { useApp } from '../../context';
import { ARTIFACTS, WORK_PLAN } from '../../data';

export default function WorkOverview() {
  const { act, setWorkTab } = useApp();

  return (
    <div>
      <Row gutter={[14, 14]} style={{ marginBottom: 14 }}>
        <Col xs={12} xl={6}>
          <StatCard label="工作流进度" value="68%" foot="4 / 6 个节点已完成或正在执行" icon="workflow" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="任务数量" value="06" foot="2 个进行中 · 2 个待处理" icon="kanban" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="参与员工" value="04" foot="来自研发与质量团队" icon="users" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="交付产物" value="05" foot="PRD、方案、代码与记录" icon="file" />
        </Col>
      </Row>

      <Row gutter={[14, 14]}>
        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <SectionHead
              title="执行计划"
              sub="当前工作流的关键阶段"
              extra={
                <Button type="link" className="link-btn" onClick={() => setWorkTab('workflow')}>
                  打开工作流 →
                </Button>
              }
            />
            <div style={{ marginTop: 18 }}>
              {WORK_PLAN.map((step) => (
                <div className="activity-item" key={step.title}>
                  <div
                    className="activity-symbol"
                    style={
                      step.tone === 'success' ? { color: '#29976d', background: '#eaf7f1' } : undefined
                    }
                  >
                    <AppIcon name={step.icon} />
                  </div>
                  <div className="activity-text">
                    <b>{step.title}</b>
                    <div className="tiny muted">{step.sub}</div>
                  </div>
                  <SoftTag color={step.color}>{step.status}</SoftTag>
                </div>
              ))}
            </div>
          </Card>
        </Col>

        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <SectionHead
              title="参与员工"
              sub="本次工作项的执行分配"
              extra={
                <Button type="link" className="link-btn" onClick={() => setWorkTab('room')}>
                  打开协作室 →
                </Button>
              }
            />
            <div style={{ marginTop: 15, display: 'grid', gap: 14 }}>
              {['arch', 'fe', 'be', 'qa'].map((id) => (
                <div className="between" key={id}>
                  <Person id={id} />
                  <SoftTag color={id === 'qa' ? 'amber' : 'green'}>{id === 'qa' ? '等待中' : '执行中'}</SoftTag>
                </div>
              ))}
            </div>
          </Card>
        </Col>
      </Row>

      <Card style={{ marginTop: 14 }} styles={{ body: { padding: 17 } }}>
        <SectionHead
          title="最近交付成果"
          sub="由工作流执行产生并归档的产物"
          extra={
            <Button type="link" className="link-btn" onClick={() => setWorkTab('artifacts')}>
              查看全部 →
            </Button>
          }
        />
        <div style={{ marginTop: 6 }}>
          {ARTIFACTS.slice(0, 3).map((item) => (
            <div className="artifact-row" key={item.name}>
              <div className={`file-icon ${item.tone === 'orange' ? 'orange' : item.tone === 'green' ? 'green' : ''}`}>
                {item.icon}
              </div>
              <div className="file-meta">
                <div className="file-name">{item.name}</div>
                <div className="file-desc">{item.desc}</div>
              </div>
              <SoftTag color={item.statusColor}>{item.status}</SoftTag>
              {item.action && (
                <Button type="link" className="link-btn" onClick={() => act('previewArtifact')}>
                  {item.action}
                </Button>
              )}
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}
