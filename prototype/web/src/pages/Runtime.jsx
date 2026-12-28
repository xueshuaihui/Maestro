import React from 'react';
import { Button, Card, Col, Row } from 'antd';
import AppIcon from '../components/icons';
import { PageHeader, SoftTag, StatCard } from '../components/ui';
import { useApp } from '../context';
import { CLI_ROWS, DEVICES } from '../data';

export default function Runtime() {
  const { act } = useApp();

  return (
    <div>
      <PageHeader
        title="执行环境"
        desc="发现、验证和管理本地 Agent CLI 与远程执行设备。"
        actions={
          <>
            <Button icon={<AppIcon name="activity" />} onClick={() => act('scanRuntime')}>
              重新扫描
            </Button>
            <Button type="primary" onClick={() => act('addRuntime')}>
              ＋ 添加执行设备
            </Button>
          </>
        }
      />

      <Row gutter={[14, 14]} style={{ marginBottom: 14 }}>
        <Col xs={24} md={8}>
          <StatCard label="执行设备" value="02" foot="2 台在线 · 0 台异常" icon="cpu" />
        </Col>
        <Col xs={24} md={8}>
          <StatCard label="已发现客户端" value="04" foot="3 个已验证 · 1 个待验证" icon="bot" />
        </Col>
        <Col xs={24} md={8}>
          <StatCard label="运行中 Session" value="03" foot="均已持久化运行标识" icon="activity" />
        </Col>
      </Row>

      <Card style={{ marginBottom: 14 }} styles={{ body: { padding: 17 } }}>
        <div className="between">
          <div>
            <div className="section-title">执行设备</div>
            <div className="section-sub">Runtime Worker 注册与健康状态</div>
          </div>
          <SoftTag color="green">全部正常</SoftTag>
        </div>
        <Row gutter={[14, 14]} style={{ marginTop: 14 }}>
          {DEVICES.map((device) => (
            <Col xs={24} xl={12} key={device.name}>
              <Card className="runtime-card" styles={{ body: { padding: 15 } }}>
                <div className="runtime-header">
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <div className="runtime-logo">{device.logo}</div>
                    <div>
                      <b style={{ fontSize: 11 }}>{device.name}</b>
                      <div className="tiny muted">{device.meta}</div>
                    </div>
                  </div>
                  <SoftTag color="green">在线</SoftTag>
                </div>
                <div className="runtime-feature">
                  {device.features.map((feature) => (
                    <span key={feature}>{feature}</span>
                  ))}
                </div>
                <div className="divider" />
                <div className="between">
                  <span className="tiny muted">{device.cli}</span>
                  <Button type="link" className="link-btn" onClick={() => act('deviceDetail')}>
                    设备详情 →
                  </Button>
                </div>
              </Card>
            </Col>
          ))}
        </Row>
      </Card>

      <Card styles={{ body: { padding: 17 } }}>
        <div className="between">
          <div>
            <div className="section-title">Agent CLI 注册表</div>
            <div className="section-sub">动态发现结果、协议适配和能力验证</div>
          </div>
          <Button onClick={() => act('addCli')}>手动注册 CLI</Button>
        </div>
        <div style={{ marginTop: 6 }}>
          {CLI_ROWS.map((row) => (
            <div className="artifact-row" key={row.name}>
              <div className="runtime-logo" style={{ width: 34, height: 34 }}>
                {row.logo}
              </div>
              <div className="file-meta">
                <div className="file-name">{row.name}</div>
                <div className="file-desc">{row.desc}</div>
              </div>
              <SoftTag color={row.color}>{row.status}</SoftTag>
              <Button type="link" className="link-btn" onClick={() => act('capability')}>
                能力检测 →
              </Button>
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}
