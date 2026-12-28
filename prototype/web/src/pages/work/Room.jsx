import React, { useEffect, useRef, useState } from 'react';
import { Avatar, Button, Input } from 'antd';
import { MoreOutlined, SendOutlined } from '@ant-design/icons';
import { Person, SoftTag } from '../../components/ui';
import { useApp } from '../../context';

const { TextArea } = Input;

const AVATAR_TONES = {
  purple: { bg: '#f1edfa', color: '#8668be' },
  amber: { bg: '#fff4e6', color: '#b98741' },
  green: { bg: '#eaf6f0', color: '#4f9b79' },
  system: { bg: '#eff1f8', color: '#7885a9' },
  owner: { bg: '#e9e7f7', color: '#695ba6' },
};

export default function Room() {
  const { roomFeed, act } = useApp();
  const [text, setText] = useState('');
  const feedRef = useRef(null);

  useEffect(() => {
    if (feedRef.current) feedRef.current.scrollTop = feedRef.current.scrollHeight;
  }, [roomFeed]);

  const send = () => {
    if (!text.trim()) return;
    act('sendRoom', { text });
    setText('');
  };

  return (
    <div>
      <div className="toolbar">
        <div>
          <div className="section-title">研发团队协作室</div>
          <div className="section-sub">围绕当前工作项的共享讨论、任务交接、评审和决策记录。</div>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <SoftTag color="green">4 名员工参与</SoftTag>
          <Button onClick={() => act('roomSettings')}>协作设置</Button>
        </div>
      </div>

      <div className="room-layout">
        <aside className="room-side">
          <div className="between">
            <b style={{ fontSize: 11 }}>参与成员</b>
            <span className="tiny muted">4</span>
          </div>
          <div style={{ display: 'grid', gap: 13, marginTop: 14 }}>
            {['arch', 'fe', 'be', 'qa'].map((id) => (
              <div className="between" key={id}>
                <Person id={id} />
                <span className="dot" style={{ width: 6, height: 6 }} />
              </div>
            ))}
          </div>
          <div className="divider" />
          <b style={{ fontSize: 10 }}>协作范围</b>
          <div className="tiny muted" style={{ marginTop: 7, lineHeight: 1.8 }}>
            ● 当前工作项
            <br />● 研发团队
            <br />● 关联工作流 RUN-014
          </div>
        </aside>

        <section className="room-main">
          <div className="chat-head">
            <div>
              <b style={{ fontSize: 11 }}>团队讨论与交接</b>
              <div className="tiny muted">消息按发生时间汇总；各员工执行 Session 独立。</div>
            </div>
            <Button type="text" icon={<MoreOutlined />} onClick={() => act('roomFilter')} />
          </div>

          <div className="room-feed" ref={feedRef}>
            {roomFeed.map((entry) => {
              const tone = AVATAR_TONES[entry.color] || AVATAR_TONES.system;
              return (
                <div className="feed-entry" key={entry.id}>
                  <Avatar shape="square" size={32} style={{ background: tone.bg, color: tone.color, borderRadius: 10, fontWeight: 700, flex: '0 0 auto' }}>
                    {entry.initial}
                  </Avatar>
                  <div className="feed-content">
                    <div className="feed-head">
                      <b>{entry.who}</b>
                      <span>{entry.time}</span>
                      <SoftTag color={entry.tagColor}>{entry.tag}</SoftTag>
                    </div>
                    <div className={`feed-card${entry.highlight ? ' highlight' : ''}`}>
                      {entry.text}
                      {entry.actions?.length > 0 && (
                        <div className="feed-actions">
                          {entry.actions.map((action) => (
                            <Button size="small" key={action.label} onClick={() => act(action.action)}>
                              {action.label}
                            </Button>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>

          <div className="room-compose">
            <div className="chat-input">
              <TextArea
                placeholder="向团队发送消息，@员工提问，或创建任务交接……"
                value={text}
                onChange={(e) => setText(e.target.value)}
                style={{ minHeight: 38 }}
              />
              <div className="chat-input-actions">
                <span className="tiny muted">消息将进入工作项协作时间线</span>
                <Button type="primary" onClick={send}>
                  发送 <SendOutlined />
                </Button>
              </div>
            </div>
          </div>
        </section>

        <aside className="room-right">
          <div className="context-title">协作摘要</div>
          <div className="room-stat">
            <span className="muted">讨论消息</span>
            <b>18</b>
          </div>
          <div className="room-stat">
            <span className="muted">任务交接</span>
            <b>4</b>
          </div>
          <div className="room-stat">
            <span className="muted">待处理问题</span>
            <b style={{ color: '#bd8128' }}>1</b>
          </div>
          <div className="room-stat">
            <span className="muted">已发布产物</span>
            <b>3</b>
          </div>
          <div className="divider" />
          <div className="context-title">关联任务</div>
          <div className="context-row">
            <b className="small">MA-24</b>
            <div className="tiny muted">权限管理 API</div>
            <SoftTag color="blue">执行中</SoftTag>
          </div>
          <div className="context-row">
            <b className="small">MA-25</b>
            <div className="tiny muted">权限管理界面</div>
            <SoftTag color="blue">执行中</SoftTag>
          </div>
          <div className="context-row">
            <b className="small">MA-27</b>
            <div className="tiny muted">验收用例设计</div>
            <SoftTag color="amber">等待中</SoftTag>
          </div>
        </aside>
      </div>
    </div>
  );
}
