import React from 'react';
import { Button, Card, Col, Row } from 'antd';
import AppIcon from '../components/icons';
import { PageHeader, SoftTag, StatCard } from '../components/ui';
import { useApp } from '../context';
import { KNOWLEDGE_SPACES, KNOWLEDGE_UPDATES } from '../data';

export default function Knowledge() {
  const { act } = useApp();

  return (
    <div>
      <PageHeader
        title="知识中心"
        desc="沉淀组织规范、项目上下文、架构决策和经过确认的执行经验。"
        actions={<Button onClick={() => act('newKnowledge')}>＋ 新建知识</Button>}
      />

      <Row gutter={[14, 14]} style={{ marginBottom: 14 }}>
        <Col xs={24} md={8}>
          <StatCard label="组织知识" value="24" foot="团队制度与角色规范" icon="book" />
        </Col>
        <Col xs={24} md={8}>
          <StatCard label="项目知识" value="38" foot="需求、架构与工程文档" icon="file" />
        </Col>
        <Col xs={24} md={8}>
          <StatCard label="待确认经验" value="04" foot="需要人工确认后纳入知识库" icon="clock" />
        </Col>
      </Row>

      <Row gutter={[14, 14]}>
        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <div className="section-title">知识空间</div>
            <div style={{ marginTop: 10 }}>
              {KNOWLEDGE_SPACES.map((space) => (
                <div className="activity-item" key={space.name}>
                  <div className="activity-symbol">
                    <AppIcon name={space.icon} />
                  </div>
                  <div className="activity-text">
                    <b>{space.name}</b>
                    <div className="tiny muted">{space.desc}</div>
                  </div>
                  <span className="tiny muted">{space.count}</span>
                </div>
              ))}
            </div>
          </Card>
        </Col>

        <Col xs={24} xl={12}>
          <Card styles={{ body: { padding: 17 } }}>
            <div className="section-title">最近更新</div>
            <div style={{ marginTop: 10 }}>
              {KNOWLEDGE_UPDATES.map((item) => (
                <div className="activity-item" key={item.name}>
                  <div className="activity-symbol">
                    <AppIcon name="file" />
                  </div>
                  <div className="activity-text">
                    <b>{item.name}</b>
                    <div className="tiny muted">{item.sub}</div>
                  </div>
                </div>
              ))}
            </div>
          </Card>
        </Col>
      </Row>
    </div>
  );
}
