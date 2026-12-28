import React, { useEffect, useRef, useState } from 'react';
import { Avatar, Button, Input } from 'antd';
import { AreaChartOutlined, MoreOutlined, PaperClipOutlined, PlusOutlined, SendOutlined } from '@ant-design/icons';
import { Person, SoftTag } from '../../components/ui';
import { useApp } from '../../context';
import { CHAT_BASE, EMPLOYEES, findEmployee } from '../../data';

const { TextArea } = Input;

const AVATAR_TONES = {
  blue: { bg: '#eef1fb', color: '#6475bd' },
  green: { bg: '#eaf6f0', color: '#4f9b79' },
  purple: { bg: '#f1edfa', color: '#8668be' },
  amber: { bg: '#fff4e6', color: '#b98741' },
  rose: { bg: '#fff0f0', color: '#bb7474' },
};

export default function Chat() {
  const { chatEmployee, setChatEmployee, extraChats, act } = useApp();
  const [text, setText] = useState('');
  const messagesRef = useRef(null);

  const employee = findEmployee(chatEmployee);
  const messages = [...(CHAT_BASE[chatEmployee] || CHAT_BASE.arch), ...(extraChats[chatEmployee] || [])];

  useEffect(() => {
    if (messagesRef.current) messagesRef.current.scrollTop = messagesRef.current.scrollHeight;
  }, [messages.length, chatEmployee]);

  const send = () => {
    if (!text.trim()) return;
    act('sendChat', { text });
    setText('');
  };

  return (
    <div>
      <div className="toolbar">
        <div>
          <div className="section-title">员工独立会话</div>
          <div className="section-sub">与 AI 员工直接交互；每个任务执行会话保持独立上下文。</div>
        </div>
        <Button onClick={() => act('newChat')}>＋ 新建会话</Button>
      </div>

      <div className="chat-layout">
        <aside className="chat-list">
          <div className="between">
            <div className="chat-list-head">员工会话</div>
            <Button type="text" size="small" icon={<PlusOutlined />} />
          </div>
          {EMPLOYEES.map((p) => (
            <div
              key={p.id}
              className={`chat-person${p.id === chatEmployee ? ' active' : ''}`}
              onClick={() => setChatEmployee(p.id)}
            >
              <Avatar
                shape="square"
                size={32}
                style={{
                  background: (AVATAR_TONES[p.color] || AVATAR_TONES.blue).bg,
                  color: (AVATAR_TONES[p.color] || AVATAR_TONES.blue).color,
                  borderRadius: 9,
                  fontWeight: 700,
                  fontSize: 12,
                  flex: '0 0 auto',
                }}
              >
                {p.initial}
              </Avatar>
              <div style={{ minWidth: 0, flex: 1 }}>
                <div className="person-name">{p.name}</div>
                <div className="person-role">{p.title}</div>
              </div>
              {p.id === 'arch' && <span className="dot" />}
            </div>
          ))}
          <div className="divider" />
          <div className="chat-list-head">会话类型</div>
          <div className="tiny muted" style={{ padding: '5px 7px' }}>
            ● 当前工作项执行会话
          </div>
          <div className="tiny muted" style={{ padding: '5px 7px' }}>
            ○ 自由咨询会话
          </div>
        </aside>

        <section className="chat-main">
          <div className="chat-head">
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
              <Person id={chatEmployee} />
              <div className="tiny muted" style={{ flex: '0 0 auto' }}>
                {employee.cli} · Session 已恢复
              </div>
            </div>
            <div style={{ display: 'flex', gap: 8 }}>
              <Button type="text" icon={<AreaChartOutlined />} title="查看运行日志" onClick={() => act('logs')} />
              <Button type="text" icon={<MoreOutlined />} title="更多操作" onClick={() => act('chatMore')} />
            </div>
          </div>

          <div className="chat-messages" ref={messagesRef}>
            {messages.map((m, index) => {
              const mine = m.who === 'mine';
              const p = EMPLOYEES.find((e) => e.name === m.name);
              const tone = AVATAR_TONES[p?.color] || AVATAR_TONES.blue;
              return (
                <div className={`message${mine ? ' mine' : ''}`} key={`${m.name}-${m.time}-${index}`}>
                  {!mine && (
                    <Avatar
                      size={27}
                      style={{
                        background: tone.bg,
                        color: tone.color,
                        fontSize: 10,
                        fontWeight: 700,
                        flex: '0 0 auto',
                      }}
                    >
                      {p?.initial || 'AI'}
                    </Avatar>
                  )}
                  <div className="message-body">
                    <div className="message-name">
                      {m.name} · {m.time}
                    </div>
                    <div className="bubble">{m.text}</div>
                  </div>
                </div>
              );
            })}
          </div>

          <div className="chat-input-wrap">
            <div className="chat-input">
              <TextArea
                placeholder={`向 ${employee.name} 发送消息，使用 @ 关联其他员工或任务……`}
                value={text}
                onChange={(e) => setText(e.target.value)}
              />
              <div className="chat-input-actions">
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <Button type="text" size="small" icon={<PaperClipOutlined />} title="添加附件" />
                  <span className="tiny muted">当前上下文：权限管理需求</span>
                </div>
                <Button type="primary" onClick={send}>
                  发送 <SendOutlined />
                </Button>
              </div>
            </div>
          </div>
        </section>

        <aside className="chat-context">
          <div className="context-title">会话上下文</div>
          <div className="context-row">
            <div className="context-label">关联工作项</div>
            <div className="context-value">实现组织权限管理系统</div>
          </div>
          <div className="context-row">
            <div className="context-label">执行任务</div>
            <div className="context-value">{employee.task}</div>
          </div>
          <div className="context-row">
            <div className="context-label">Agent CLI</div>
            <div className="context-value">{employee.cli}</div>
          </div>
          <div className="context-row">
            <div className="context-label">Session 状态</div>
            <SoftTag color="green">运行中</SoftTag>
          </div>
          <div className="context-row">
            <div className="context-label">关联产物</div>
            <div className="context-value">技术方案、API 契约、代码变更</div>
          </div>
          <div className="context-row">
            <div className="context-label">可用操作</div>
            <div style={{ display: 'grid', gap: 6, marginTop: 7 }}>
              <Button onClick={() => act('pauseSession')}>暂停会话</Button>
              <Button onClick={() => act('handoff')}>创建交接</Button>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}
