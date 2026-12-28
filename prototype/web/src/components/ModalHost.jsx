import React, { useState } from 'react';
import { Button, Input, Modal, Select, Space, Tag } from 'antd';import { useApp } from '../context';
import { SoftTag, Person, Field, InfoBox } from './ui';
import { EMPLOYEES, findEmployee, taskStatusLabel } from '../data';

const { TextArea } = Input;

function ModalTitle({ eyebrow, title }) {
  return (
    <div>
      {eyebrow && <div className="eyebrow" style={{ marginBottom: 4 }}>{eyebrow}</div>}
      <div style={{ fontSize: 16, fontWeight: 730 }}>{title}</div>
    </div>
  );
}

function Footer({ children }) {
  return <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>{children}</div>;
}

export default function ModalHost() {
  const { modal, closeModal, act, tasks, nodes, selectedNode, chatEmployee } = useApp();
  if (!modal) return null;

  const handleCancel = () => closeModal();
  const common = {
    open: true,
    onCancel: handleCancel,
    centered: true,
    width: 540,
    destroyOnClose: true,
    maskClosable: true,
    styles: { body: { padding: '20px 24px 4px' } },
  };

  switch (modal.type) {
    case 'newWork':
      return <NewWorkModal {...common} prefill={modal.prefill} act={act} />;
    case 'addTask':
      return <AddTaskModal {...common} act={act} />;
    case 'taskDetail':
      return <TaskDetailModal {...common} act={act} tasks={tasks} taskId={modal.taskId} />;
    case 'employee':
      return <EmployeeModal {...common} act={act} employeeId={modal.employeeId} />;
    case 'approve':
      return <ApproveModal {...common} act={act} />;
    case 'workActions':
      return <WorkActionsModal {...common} act={act} />;
    case 'editNode':
      return <EditNodeModal {...common} act={act} nodes={nodes} selectedNode={selectedNode} />;
    case 'handoff':
      return <HandoffModal {...common} act={act} chatEmployee={chatEmployee} />;
    case 'reply':
      return <ReplyModal {...common} act={act} />;
    case 'artifact':
      return <ArtifactModal {...common} />;
    case 'addEmployee':
      return <AddEmployeeModal {...common} act={act} />;
    case 'capability':
      return <CapabilityModal {...common} width={480} />;
    default:
      return null;
  }
}

/* ---------------- 新建工作 ---------------- */

function NewWorkModal({ open, onCancel, prefill, act }) {
  const [title, setTitle] = useState(prefill || '');
  const [project, setProject] = useState('Maestro 产品研发');
  const [desc, setDesc] = useState('');

  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle eyebrow="NEW WORK ITEM" title="创建新的工作项" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>取消</Button>
          <Button type="primary" onClick={() => act('createWork', { title })}>
            创建并进入规划
          </Button>
        </Footer>
      }
    >
      <Field label="工作目标">
        <Input
          placeholder="例如：实现组织权限管理系统"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
        />
      </Field>
      <Field label="所属项目">
        <Select
          style={{ width: '100%' }}
          value={project}
          onChange={setProject}
          options={['Maestro 产品研发', '客户门户重构', '自动化测试平台'].map((v) => ({ value: v, label: v }))}
        />
      </Field>
      <Field label="背景和期望结果">
        <TextArea
          rows={3}
          placeholder="描述业务背景、约束和验收目标……"
          value={desc}
          onChange={(e) => setDesc(e.target.value)}
        />
      </Field>
      <Field label="组织建议">
        <Space size={8} wrap>
          <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5 }}>
            推荐：研发团队
          </Tag>
          <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5 }}>
            推荐：完整软件研发流程
          </Tag>
          <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5 }}>
            执行时分配 Agent CLI
          </Tag>
        </Space>
      </Field>
    </Modal>
  );
}

/* ---------------- 新建任务 ---------------- */

function AddTaskModal({ open, onCancel, act }) {
  const [title, setTitle] = useState('');
  const [desc, setDesc] = useState('');
  const [owner, setOwner] = useState(EMPLOYEES[0].id);
  const [status, setStatus] = useState('todo');

  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="新建任务" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>取消</Button>
          <Button type="primary" onClick={() => act('createTask', { title, desc, owner, status })}>
            创建任务
          </Button>
        </Footer>
      }
    >
      <Field label="任务名称">
        <Input placeholder="输入任务名称" value={title} onChange={(e) => setTitle(e.target.value)} />
      </Field>
      <Field label="任务说明">
        <TextArea rows={3} placeholder="描述任务内容和完成标准" value={desc} onChange={(e) => setDesc(e.target.value)} />
      </Field>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
        <Field label="执行员工">
          <Select
            style={{ width: '100%' }}
            value={owner}
            onChange={setOwner}
            options={EMPLOYEES.map((p) => ({ value: p.id, label: `${p.name} · ${p.title}` }))}
          />
        </Field>
        <Field label="初始状态">
          <Select
            style={{ width: '100%' }}
            value={status}
            onChange={setStatus}
            options={[
              { value: 'todo', label: '待处理' },
              { value: 'doing', label: '进行中' },
            ]}
          />
        </Field>
      </div>
    </Modal>
  );
}

/* ---------------- 任务详情 ---------------- */

function TaskDetailModal({ open, onCancel, act, tasks, taskId }) {
  const task = tasks.find((t) => t.id === taskId);
  if (!task) return null;
  const statusColor =
    task.status === 'done' ? 'green' : task.status === 'doing' ? 'blue' : 'amber';
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle eyebrow={`${task.id} · WORK TASK`} title={task.title} />}
      footer={
        <Footer>
          <Button onClick={() => act('openTaskChat', { owner: task.owner })}>与员工对话</Button>
          <Button type="primary" onClick={onCancel}>
            完成查看
          </Button>
        </Footer>
      }
    >
      <Space size={8} wrap style={{ marginBottom: 6 }}>
        <SoftTag color={statusColor}>{taskStatusLabel(task.status)}</SoftTag>
        <SoftTag>{`${task.priority}优先级`}</SoftTag>
      </Space>
      <p className="small muted" style={{ lineHeight: 1.7, margin: '10px 0 16px' }}>
        {task.desc}
      </p>
      <Field label="执行员工">
        <Person id={task.owner} />
      </Field>
      <Field label="完成标准">
        <InfoBox>
          实现任务目标，提交可审查的变更，并通过关联测试或验收检查。完成状态由执行结果与质量验证确认。
        </InfoBox>
      </Field>
    </Modal>
  );
}

/* ---------------- 员工档案 ---------------- */

function EmployeeModal({ open, onCancel, act, employeeId }) {
  const p = findEmployee(employeeId);
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="员工档案" />}
      footer={
        <Footer>
          <Button onClick={() => act('assignEmployee')}>分配工作</Button>
          <Button type="primary" onClick={() => act('chatEmployee', { owner: employeeId })}>
            与员工交谈
          </Button>
        </Footer>
      }
    >
      <div className="between" style={{ gap: 12, justifyContent: 'flex-start', marginBottom: 6 }}>
        <Person id={employeeId} />
        <SoftTag color={p.status === 'running' ? 'green' : 'amber'}>
          {p.status === 'running' ? '执行中' : p.status === 'waiting' ? '等待中' : '空闲'}
        </SoftTag>
      </div>
      <div className="divider" />
      <Field label="专业能力">
        <Space size={8} wrap>
          <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5 }}>{p.role}</Tag>
          <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5 }}>协作交接</Tag>
          <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5 }}>结构化产物</Tag>
        </Space>
      </Field>
      <Field label="当前工作">
        <div className="small">{p.task}</div>
      </Field>
      <Field label="本次工作流执行时使用的客户端">
        <div className="small">
          {p.cli} <span className="tiny muted">（非员工永久绑定）</span>
        </div>
      </Field>
    </Modal>
  );
}

/* ---------------- 审批与决策 ---------------- */

function ApproveModal({ open, onCancel, act }) {
  const [opinion, setOpinion] = useState('');
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="审批与决策" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>退回补充</Button>
          <Button type="primary" onClick={() => act('approveDone')}>
            批准并记录
          </Button>
        </Footer>
      }
    >
      <InfoBox>
        研发负责人建议第一阶段采用组织内角色组合，不实现任意多级角色继承，以降低权限计算和维护复杂度。
      </InfoBox>
      <Field label="审批意见">
        <TextArea rows={4} placeholder="填写补充意见或约束（可选）" value={opinion} onChange={(e) => setOpinion(e.target.value)} />
      </Field>
    </Modal>
  );
}

/* ---------------- 工作项操作 ---------------- */

function WorkActionsModal({ open, onCancel, act }) {
  return (
    <Modal open={open} onCancel={onCancel} centered destroyOnClose width={540} title={<ModalTitle title="工作项操作" />} footer={null}>
      <div style={{ display: 'grid', gap: 8, paddingBottom: 16 }}>
        <Button onClick={() => act('duplicateWork')}>复制工作项</Button>
        <Button onClick={() => act('archiveWork')}>归档工作项</Button>
        <Button onClick={() => act('exportWork')}>导出工作记录</Button>
      </div>
    </Modal>
  );
}

/* ---------------- 编辑节点 ---------------- */

function EditNodeModal({ open, onCancel, act, nodes, selectedNode }) {
  const node = nodes.find((n) => n.id === selectedNode) || nodes[0];
  const [name, setName] = useState(node?.name || '');
  const [detail, setDetail] = useState(node?.detail || '');
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="编辑工作流节点" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>取消</Button>
          <Button type="primary" onClick={() => act('saveNode', { name, detail })}>
            保存
          </Button>
        </Footer>
      }
    >
      <Field label="节点名称">
        <Input value={name} onChange={(e) => setName(e.target.value)} />
      </Field>
      <Field label="节点说明">
        <TextArea rows={4} value={detail} onChange={(e) => setDetail(e.target.value)} />
      </Field>
    </Modal>
  );
}

/* ---------------- 创建交接 ---------------- */

function HandoffModal({ open, onCancel, act, chatEmployee }) {
  const options = EMPLOYEES.filter((e) => e.id !== chatEmployee);
  const [target, setTarget] = useState(options[0]?.id);
  const [content, setContent] = useState('');
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="创建任务交接" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>取消</Button>
          <Button type="primary" onClick={() => act('handoffDone')}>
            创建交接
          </Button>
        </Footer>
      }
    >
      <Field label="交接给">
        <Select
          style={{ width: '100%' }}
          value={target}
          onChange={setTarget}
          options={options.map((e) => ({ value: e.id, label: `${e.name} · ${e.title}` }))}
        />
      </Field>
      <Field label="交接内容">
        <TextArea
          rows={4}
          placeholder="说明已完成内容、待处理事项、输入产物和验收要求"
          value={content}
          onChange={(e) => setContent(e.target.value)}
        />
      </Field>
    </Modal>
  );
}

/* ---------------- 回复问题 ---------------- */

function ReplyModal({ open, onCancel, act }) {
  const [text, setText] = useState('');
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="回复协作问题" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>取消</Button>
          <Button type="primary" onClick={() => act('replyDone')}>
            发布回复
          </Button>
        </Footer>
      }
    >
      <InfoBox>后端工程师：角色列表接口是否一次性返回资源权限树，还是按需加载？</InfoBox>
      <Field label="回复内容">
        <TextArea rows={4} placeholder="输入回复或决策" value={text} onChange={(e) => setText(e.target.value)} />
      </Field>
    </Modal>
  );
}

/* ---------------- 产物预览 ---------------- */

function ArtifactModal({ open, onCancel }) {
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="产物预览" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>关闭</Button>
          <Button type="primary" onClick={onCancel}>
            打开完整文档
          </Button>
        </Footer>
      }
    >
      <InfoBox>
        <b>权限模型与技术方案</b>
        <br />
        采用组织内 RBAC 权限模型，角色与资源权限通过显式关联管理。第一阶段不实现任意多级角色继承，并保留未来扩展点。
        <br />
        <br />
        产物来源：研发负责人 · 架构设计节点
        <br />
        版本：v1.0 · 已发布
      </InfoBox>
      <div style={{ height: 8 }} />
    </Modal>
  );
}

/* ---------------- 创建 AI 员工 ---------------- */

function AddEmployeeModal({ open, onCancel, act }) {
  const [name, setName] = useState('');
  const [role, setRole] = useState('产品经理');
  const [team, setTeam] = useState('研发团队');
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={540}
      title={<ModalTitle title="创建 AI 员工" />}
      footer={
        <Footer>
          <Button onClick={onCancel}>取消</Button>
          <Button type="primary" onClick={() => act('closeModal')}>
            创建员工档案
          </Button>
        </Footer>
      }
    >
      <Field label="员工名称">
        <Input placeholder="输入员工名称" value={name} onChange={(e) => setName(e.target.value)} />
      </Field>
      <Field label="专业角色">
        <Select
          style={{ width: '100%' }}
          value={role}
          onChange={setRole}
          options={['产品经理', '研发负责人', '前端工程师', '后端工程师', 'QA 工程师'].map((v) => ({ value: v, label: v }))}
        />
      </Field>
      <Field label="所属团队">
        <Select
          style={{ width: '100%' }}
          value={team}
          onChange={setTeam}
          options={['研发团队', '产品团队', '质量团队'].map((v) => ({ value: v, label: v }))}
        />
      </Field>
    </Modal>
  );
}

/* ---------------- 能力检测 ---------------- */

function CapabilityModal({ open, onCancel, width }) {
  const caps = [
    ['Host 启动', '已验证'],
    ['Session Create', '已验证'],
    ['Session Resume', '已验证'],
    ['Permission', '已验证'],
    ['Streaming', '已验证'],
    ['Multi-session', '待验证'],
  ];
  return (
    <Modal
      open={open}
      onCancel={onCancel}
      centered
      destroyOnClose
      width={width}
      title={<ModalTitle title="Agent 能力检测" />}
      footer={null}
    >
      <div style={{ display: 'grid', gap: 10, marginBottom: 12 }}>
        {caps.map(([name, status]) => (
          <div className="between" key={name}>
            <span className="small">{name}</span>
            <SoftTag color={status === '已验证' ? 'green' : 'amber'}>{status}</SoftTag>
          </div>
        ))}
      </div>
      <div className="tiny muted" style={{ marginBottom: 16 }}>
        能力结果应绑定具体 CLI 版本、操作系统和适配器版本。
      </div>
    </Modal>
  );
}
