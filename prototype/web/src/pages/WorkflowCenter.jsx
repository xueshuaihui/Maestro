import React from 'react';
import { Button, Card, Col, Row, Tabs } from 'antd';
import AppIcon from '../components/icons';
import { PageHeader, SoftTag } from '../components/ui';
import { useApp } from '../context';
import { WORKFLOW_RUNS, WORKFLOW_TEMPLATES } from '../data';
import WorkflowCanvas from './work/WorkflowCanvas';

export default function WorkflowCenter() {
  const { wfTab, setWfTab, act, navigate } = useApp();

  return (
    <div>
      <PageHeader
        title="工作流中心"
        desc="设计可复用的软件生产流程，并观察每次运行的执行情况。"
        actions={
          <>
            <Button onClick={() => act('importWorkflow')}>导入模板</Button>
            <Button type="primary" onClick={() => act('newWorkflow')}>
              ＋ 新建工作流
            </Button>
          </>
        }
      />

      <Tabs
        activeKey={wfTab}
        onChange={setWfTab}
        items={[
          { key: 'templates', label: '流程模板' },
          { key: 'designer', label: '设计器' },
          { key: 'runs', label: '运行实例' },
        ]}
      />

      {wfTab === 'templates' && (
        <Row gutter={[14, 14]}>
          {WORKFLOW_TEMPLATES.map((template, index) => (
            <Col xs={24} md={12} xl={8} key={template.name}>
              <Card styles={{ body: { padding: 17 } }}>
                <div className="between">
                  <div className="stat-icon">
                    <AppIcon name="workflow" />
                  </div>
                  <SoftTag color={index === 0 ? 'green' : ''}>{template.tag}</SoftTag>
                </div>
                <div style={{ fontSize: 12, fontWeight: 700, margin: '13px 0 6px' }}>{template.name}</div>
                <div className="small muted" style={{ minHeight: 38, lineHeight: 1.6 }}>
                  {template.desc}
                </div>
                <div className="divider" />
                <div className="between">
                  <span className="tiny muted">
                    {template.nodes} · v1.{index + 1}
                  </span>
                  <Button type="link" className="link-btn" onClick={() => act('useTemplate')}>
                    使用模板 →
                  </Button>
                </div>
              </Card>
            </Col>
          ))}
        </Row>
      )}

      {wfTab === 'designer' && <WorkflowCanvas />}

      {wfTab === 'runs' && (
        <Card styles={{ body: { padding: 17 } }}>
          <div className="between">
            <div>
              <div className="section-title">最近运行实例</div>
              <div className="section-sub">工作流运行记录与恢复状态</div>
            </div>
            <Button onClick={() => act('refresh')}>刷新</Button>
          </div>
          <div style={{ marginTop: 10 }}>
            {WORKFLOW_RUNS.map((run) => (
              <div className="activity-item" key={run.name}>
                <div className="activity-symbol">
                  <AppIcon name="workflow" />
                </div>
                <div className="activity-text">
                  <b>{run.name}</b>
                  <div className="tiny muted">{run.sub}</div>
                </div>
                <SoftTag color={run.color}>{run.status}</SoftTag>
                <Button
                  type="link"
                  className="link-btn"
                  onClick={() => (run.action === '打开' ? navigate('work') : act('viewRun'))}
                >
                  {run.action}
                </Button>
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  );
}
