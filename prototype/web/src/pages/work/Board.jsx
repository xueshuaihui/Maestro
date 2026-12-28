import React, { useRef, useState } from 'react';
import { Avatar, Button, Card, Tag } from 'antd';
import { PlusOutlined } from '@ant-design/icons';
import { AVATAR_TONES } from '../../components/ui';
import { useApp } from '../../context';
import { findEmployee } from '../../data';

const COLUMNS = [
  { key: 'todo', title: '待处理', dot: '#aab1bd' },
  { key: 'doing', title: '进行中', dot: '#6178d6' },
  { key: 'review', title: '待审查', dot: '#d5a04b' },
  { key: 'done', title: '已完成', dot: '#42a27b' },
];

const priorityColor = (priority) =>
  priority === '高' ? '#c66b5f' : priority === '中' ? '#bb8b42' : '#8993a0';

export default function Board() {
  const { tasks, setTasks, act, toast } = useApp();
  const [dragOver, setDragOver] = useState(null);
  const [dragging, setDragging] = useState(null);
  const draggingRef = useRef(false);

  const handleDrop = (event, column) => {
    event.preventDefault();
    setDragOver(null);
    const id = event.dataTransfer.getData('text/plain') || dragging;
    if (!id) return;
    const task = tasks.find((t) => t.id === id);
    if (!task) return;
    setTasks((prev) => prev.map((t) => (t.id === id ? { ...t, status: column.key } : t)));
    toast(`任务 ${id} 已移动到「${column.title}」`);
  };

  return (
    <div>
      <div className="toolbar">
        <div className="toolbar-left">
          <Button size="small">所有任务 ⌄</Button>
          <Button size="small">全部成员 ⌄</Button>
          <Button size="small">优先级 ⌄</Button>
        </div>
        <div className="toolbar-right">
          <span className="tiny muted">拖动卡片可调整状态</span>
          <Button type="primary" onClick={() => act('addTask')}>
            ＋ 新建任务
          </Button>
        </div>
      </div>

      <div className="board">
        {COLUMNS.map((column) => {
          const columnTasks = tasks.filter((t) => t.status === column.key);
          return (
            <div
              key={column.key}
              className={`board-col${dragOver === column.key ? ' drag-over' : ''}`}
              onDragOver={(e) => {
                e.preventDefault();
                setDragOver(column.key);
              }}
              onDragLeave={() => setDragOver(null)}
              onDrop={(e) => handleDrop(e, column)}
            >
              <div className="col-head">
                <div className="col-name">
                  <span style={{ width: 7, height: 7, borderRadius: '50%', background: column.dot }} />
                  {column.title}
                  <span className="col-count">{columnTasks.length}</span>
                </div>
                <Button type="text" size="small" icon={<PlusOutlined />} onClick={() => act('addTask')} />
              </div>

              {columnTasks.map((task) => {
                const owner = findEmployee(task.owner);
                const tone = AVATAR_TONES[owner.color] || AVATAR_TONES.blue;
                return (
                  <div
                    key={task.id}
                    className={`task-drag${dragging === task.id ? ' dragging' : ''}`}
                    draggable
                    onClick={() => {
                      if (draggingRef.current) return;
                      act('taskDetail', { taskId: task.id });
                    }}
                    onDragStart={(e) => {
                      draggingRef.current = true;
                      setDragging(task.id);
                      e.dataTransfer.effectAllowed = 'move';
                      e.dataTransfer.setData('text/plain', task.id);
                    }}
                    onDragEnd={() => {
                      setDragging(null);
                      setTimeout(() => {
                        draggingRef.current = false;
                      }, 0);
                    }}
                  >
                    <Card className="task-card" styles={{ body: { padding: 12 } }}>
                      <div className="between">
                        <span className="tiny muted">{task.id}</span>
                        <span className="tiny" style={{ color: priorityColor(task.priority) }}>
                          {task.priority}优先级
                        </span>
                      </div>
                      <div className="task-title">{task.title}</div>
                      <div className="task-desc">{task.desc}</div>
                      <div
                        className="task-foot"
                        style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginTop: 10 }}
                      >
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <Avatar size={22} style={{ background: tone.bg, color: tone.color, fontSize: 9, flex: '0 0 auto' }}>
                            {owner.initial}
                          </Avatar>
                          <span className="tiny muted">{owner.name}</span>
                        </div>
                        <div style={{ display: 'flex', gap: 4, flexWrap: 'wrap', justifyContent: 'flex-end' }}>
                          {task.tags.map((tag) => (
                            <Tag
                              key={tag}
                              bordered={false}
                              style={{ marginInlineEnd: 0, background: '#f4f5f7', color: '#798391', borderRadius: 5, fontSize: 10 }}
                            >
                              {tag}
                            </Tag>
                          ))}
                        </div>
                      </div>
                    </Card>
                  </div>
                );
              })}

              <Button className="add-task" onClick={() => act('addTask')}>
                ＋ 添加任务
              </Button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
