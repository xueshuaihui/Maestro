import React from 'react';
import { Avatar, Button, Card, Col, Row, Tabs } from 'antd';
import { PageHeader, Person, SoftTag } from '../components/ui';
import { useApp } from '../context';
import { EMPLOYEES, ORG_TEAMS, ROLES, findEmployee, statusColor, statusLabel } from '../data';

export default function Org() {
  const { orgTab, setOrgTab, act } = useApp();

  return (
    <div>
      <PageHeader
        title="AI 组织"
        desc="管理组织结构、专业团队、角色能力与 AI 员工。"
        actions={
          <>
            <Button onClick={() => act('addTeam')}>＋ 新建团队</Button>
            <Button type="primary" onClick={() => act('addEmployee')}>
              ＋ 新建员工
            </Button>
          </>
        }
      />

      <Tabs
        activeKey={orgTab}
        onChange={setOrgTab}
        items={[
          { key: 'structure', label: '组织架构' },
          { key: 'employees', label: '员工目录' },
          { key: 'roles', label: '角色库' },
        ]}
      />

      {orgTab === 'structure' && <Structure />}
      {orgTab === 'employees' && <Employees />}
      {orgTab === 'roles' && <Roles />}
    </div>
  );
}

function Structure() {
  const { act } = useApp();
  const teamTones = {
    purple: { bg: '#f1edfa', color: '#8668be' },
    blue: { bg: '#eef1fb', color: '#6475bd' },
    green: { bg: '#eaf6f0', color: '#4f9b79' },
    amber: { bg: '#fff4e6', color: '#b98741' },
  };
  return (
    <div>
      <Card className="org-tree" styles={{ body: { padding: 22 } }}>
        <div className="org-root">
          <div className="org-root-card">
            <div style={{ display: 'flex', justifyContent: 'center', marginBottom: 7 }}>
              <Avatar
                shape="square"
                size={34}
                style={{ background: '#e9edfb', color: '#5066bf', borderRadius: 10, fontWeight: 700 }}
              >
                MS
              </Avatar>
            </div>
            <b style={{ fontSize: 12 }}>Maestro AI 组织</b>
            <div className="tiny muted" style={{ marginTop: 3 }}>
              组织所有者 · 6 名 AI 员工
            </div>
          </div>
        </div>

        <div className="org-teams">
          {ORG_TEAMS.map((team) => (
            <div
              key={team.name}
              className="team-cell"
              style={{ cursor: 'pointer' }}
              onClick={() => act('team', { name: team.name })}
            >
              <Card className="team-card" styles={{ body: { padding: 13 } }}>
                <div className="between">
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <Avatar
                      shape="square"
                      size={30}
                      style={{
                        background: (teamTones[team.color] || teamTones.blue).bg,
                        color: (teamTones[team.color] || teamTones.blue).color,
                        borderRadius: 9,
                        fontSize: 12,
                        fontWeight: 700,
                      }}
                    >
                      {team.name.slice(0, 1)}
                    </Avatar>
                    <b style={{ fontSize: 11 }}>{team.name}</b>
                  </div>
                  <span className="tiny muted">{team.members.length} 人</span>
                </div>
                <div className="tiny muted" style={{ marginTop: 6 }}>
                  {team.desc}
                </div>
                <div className="team-members">
                  {team.members.map((id) => {
                    const p = findEmployee(id);
                    return (
                      <div className="between" key={id}>
                        <Person id={id} withRole={false} size={26} />
                        <span className="tiny muted">{p.title}</span>
                      </div>
                    );
                  })}
                </div>
              </Card>
            </div>
          ))}
        </div>
      </Card>
      <div className="tiny muted" style={{ marginTop: 10 }}>
        提示：组织关系图描述长期隶属关系；实时任务协作关系请在工作项「协作室」中查看。
      </div>
    </div>
  );
}

function Employees() {
  const { act } = useApp();
  return (
    <Row gutter={[14, 14]}>
      {EMPLOYEES.map((p) => (
        <Col xs={24} md={12} xl={8} key={p.id}>
          <div style={{ cursor: 'pointer' }} onClick={() => act('employee', { employeeId: p.id })}>
          <Card
            className="team-card"
            styles={{ body: { padding: 15 } }}
          >
            <div className="between">
              <Person id={p.id} size={38} />
              <SoftTag color={statusColor(p.status)}>{statusLabel(p.status)}</SoftTag>
            </div>
            <div className="divider" />
            <div className="tiny muted">当前工作</div>
            <div className="small" style={{ fontWeight: 600, marginTop: 4 }}>
              {p.task}
            </div>
            <div className="between" style={{ marginTop: 12 }}>
              <span className="tiny muted">{p.team}</span>
              <span className="tiny muted">{p.cli}</span>
            </div>
          </Card>
          </div>
        </Col>
      ))}
    </Row>
  );
}

function Roles() {
  return (
    <Row gutter={[14, 14]}>
      {ROLES.map((role) => (
        <Col xs={24} md={12} xl={8} key={role.name}>
          <Card styles={{ body: { padding: 17 } }}>
            <div className="between">
              <b style={{ fontSize: 12 }}>{role.name}</b>
              <SoftTag color="green">可复用</SoftTag>
            </div>
            <div className="small muted" style={{ margin: '9px 0 13px', lineHeight: 1.6 }}>
              {role.desc}
            </div>
            <div className="tiny muted">默认团队：{role.team}</div>
          </Card>
        </Col>
      ))}
    </Row>
  );
}
