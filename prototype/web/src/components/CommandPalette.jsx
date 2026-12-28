import React, { useMemo, useState, useEffect } from 'react';
import { Input, Modal } from 'antd';
import { SEARCH_ITEMS } from '../data';

export default function CommandPalette({ open, onClose, onNavigate }) {
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (open) setQuery('');
  }, [open]);

  const items = useMemo(
    () => SEARCH_ITEMS.filter((item) => item.label.toLowerCase().includes(query.toLowerCase())),
    [query]
  );

  return (
    <Modal
      open={open}
      onCancel={onClose}
      footer={null}
      closable={false}
      width={560}
      className="command-modal"
      style={{ top: '17vh' }}
      maskClosable
      destroyOnClose
    >
      <Input
        autoFocus
        placeholder="搜索项目、工作项、员工或执行记录..."
        className="command-input"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onPressEnter={() => {
          if (items.length) {
            onNavigate(items[0].page);
            onClose();
          }
        }}
      />
      <div className="command-items">
        {items.length ? (
          items.map((item) => (
            <div
              key={`${item.label}-${item.page}`}
              className="command-item"
              onClick={() => {
                onNavigate(item.page);
                onClose();
              }}
            >
              <span>{item.label}</span>
              <span>↵</span>
            </div>
          ))
        ) : (
          <div className="tiny muted" style={{ padding: 12 }}>
            没有找到匹配结果
          </div>
        )}
      </div>
    </Modal>
  );
}
