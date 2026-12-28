import React from 'react';
import { Button, Card, Col, Row } from 'antd';
import { PageHeader, SoftTag, StatCard } from '../components/ui';
import { useApp } from '../context';
import { QUALITY_APPROVALS, QUALITY_GATES } from '../data';

export default function Quality() {
  const { act } = useApp();

  return (
    <div>
      <PageHeader
        title="质量与治理"
        desc="通过质量门禁、权限策略和审计机制，确保 AI 执行结果可验证、可追溯。"
        actions={<Button onClick={() => act('qualitySettings')}>治理设置</Button>}
      />

      <Row gutter={[14, 14]} style={{ marginBottom: 14 }}>
        <Col xs={12} xl={6}>
          <StatCard label="质量门禁" value="8" foot="6 项通过 · 2 项待验证" icon="shield" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="待审批操作" value="02" foot="发布与权限变更" icon="clock" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="测试通过率" value="96.4%" foot="最近 7 天" icon="check" />
        </Col>
        <Col xs={12} xl={6}>
          <StatCard label="审计事件" value="1,284" foot="最近 30 天" icon="activity" />
        </Col>
      </Row>

      <Row gutter={[14, 14]}>
        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <div className="section-title">工作流质量门禁</div>
            <div style={{ marginTop: 10 }}>
              {QUALITY_GATES.map((gate) => (
                <div className="activity-item" key={gate.name}>
                  <div className="activity-text">
                    <b>{gate.name}</b>
                    <div className="tiny muted">{gate.sub}</div>
                  </div>
                  <SoftTag color={gate.color}>{gate.status}</SoftTag>
                </div>
              ))}
            </div>
          </Card>
        </Col>

        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <div className="section-title">待处理审批</div>
            <div style={{ marginTop: 10 }}>
              {QUALITY_APPROVALS.map((item) => (
                <div className="activity-item" key={item.name}>
                  <div className="activity-text">
                    <b>{item.name}</b>
                    <div className="tiny muted">{item.sub}</div>
                  </div>
                  <Button onClick={() => act('approve')}>审查</Button>
                </div>
              ))}
            </div>
          </Card>
        </Col>
      </Row>
    </div>
  );
}
