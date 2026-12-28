import React from 'react';
import { Button, Card, Segmented, Tag } from 'antd';
import { CloseOutlined, MinusOutlined, PlusOutlined } from '@ant-design/icons';
import AppIcon from '../../components/icons';
import { Field, InfoBox, Person, SoftTag } from '../../components/ui';
import { useApp } from '../../context';
import { FLOW_PATHS, nodeStatusColor, nodeStatusLabel, nodeStatusShort, findEmployee } from '../../data';

export default function WorkflowCanvas() {
  const {
    nodes,
    selectedNode,
    setSelectedNode,
    workflowMode,
    setWorkflowMode,
    inspectorOpen,
    zoom,
    act,
  } = useApp();

  const node = nodes.find((n) => n.id === selectedNode) || nodes[0];

  return (
    <div>
      <div className="workflow-toolbar">
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <Segmented
            value={workflowMode}
            onChange={setWorkflowMode}
            options={[
              { label: '设计模式', value: 'design' },
              { label: '运行模式', value: 'run' },
            ]}
          />
          <span className="tiny muted">完整软件研发流程 · v1.3</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <Button onClick={() => act('fitCanvas')}>适应画布</Button>
          <Button onClick={() => act('addNode')}>＋ 添加节点</Button>
          <Button type="primary" onClick={() => act('runWorkflow')}>
            {workflowMode === 'run' ? '执行详情' : '保存模板'}
          </Button>
        </div>
      </div>

      <div
        className="workflow-layout"
        style={inspectorOpen ? undefined : { gridTemplateColumns: 'minmax(0, 1fr)' }}
      >
        <div className="canvas-wrap">
          <div className="canvas-topline">
            <Tag bordered={false} style={{ background: '#f4f5f7', color: '#798391', borderRadius: 5, fontSize: 10 }}>
              {workflowMode === 'run' ? '运行实例 · RUN-014' : '工作流模板 · 可编辑'}
            </Tag>
            <div className="canvas-zoom">
              <Button type="text" size="small" icon={<MinusOutlined />} onClick={() => act('zoomOut')} aria-label="缩小" />
              <Button type="text" size="small" icon={<PlusOutlined />} onClick={() => act('zoomIn')} aria-label="放大" />
            </div>
          </div>

          <div className="canvas-inner" style={{ transform: `scale(${zoom})` }}>
            <svg className="flow-lines" viewBox="0 0 1000 520" preserveAspectRatio="none">
              <defs>
                <marker id="arrowHead" markerWidth="7" markerHeight="7" refX="6" refY="3" orient="auto">
                  <path d="M0,0 L6,3 L0,6" fill="none" stroke="#c5ccd8" strokeWidth="1" />
                </marker>
              </defs>
              {FLOW_PATHS.map((d) => (
                <path
                  key={d}
                  d={d}
                  stroke="#c5ccd8"
                  fill="none"
                  strokeWidth="1.5"
                  markerEnd="url(#arrowHead)"
                />
              ))}
            </svg>

            {nodes.map((item) => {
              const owner = findEmployee(item.owner);
              return (
                <button
                  type="button"
                  key={item.id}
                  className={`flow-node ${item.status}${selectedNode === item.id ? ' selected' : ''}`}
                  style={{ left: `${item.x}%`, top: `${item.y}%` }}
                  onClick={() => setSelectedNode(item.id)}
                >
                  <div className="node-top">
                    <span className="node-type">{item.type}</span>
                    <SoftTag color={nodeStatusColor(item.status)} style={{ fontSize: 9, padding: '1px 6px' }}>
                      {nodeStatusShort(item.status)}
                    </SoftTag>
                  </div>
                  <div className="node-name">{item.name}</div>
                  <div className="node-bottom">
                    <span>{owner.name}</span>
                    <span>{item.status === 'done' ? '✓' : item.status === 'running' ? '●' : '○'}</span>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {inspectorOpen && node && (
          <Card className="inspector" styles={{ body: { padding: 15 } }}>
            <div className="between">
              <div className="inspector-title">节点详情</div>
              <Button type="text" size="small" icon={<CloseOutlined />} onClick={() => act('closeInspector')} />
            </div>
            <Field label="节点名称">
              <span style={{ fontWeight: 700 }}>{node.name}</span>
            </Field>
            <Field label="节点类型">
              <SoftTag color="purple">{node.type}</SoftTag>
            </Field>
            <Field label="执行成员">
              <Person id={node.owner} />
            </Field>
            <Field label="运行状态">
              <SoftTag color={nodeStatusColor(node.status)}>{nodeStatusLabel(node.status)}</SoftTag>
            </Field>
            <Field label="节点说明">
              <InfoBox>{node.detail}</InfoBox>
            </Field>
            <Field label="预期产物">{node.output}</Field>
            <div className="divider" />
            <div style={{ display: 'grid', gap: 7 }}>
              <Button block icon={<AppIcon name="messages" />} onClick={() => act('openNodeChat')}>
                与执行员工对话
              </Button>
              <Button block icon={<AppIcon name="file" />} onClick={() => act('nodeArtifacts')}>
                查看节点产物
              </Button>
              {workflowMode === 'design' && <Button block onClick={() => act('editNode')}>编辑节点属性</Button>}
            </div>
          </Card>
        )}
      </div>

      <div className="between" style={{ marginTop: 10, flexWrap: 'wrap', gap: 8 }}>
        <div className="tiny muted">节点状态基于真实执行事件与验收结果；此原型展示示例数据。</div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <SoftTag color="green">已完成</SoftTag>
          <SoftTag color="blue">执行中</SoftTag>
          <SoftTag color="amber">等待中</SoftTag>
        </div>
      </div>
    </div>
  );
}
