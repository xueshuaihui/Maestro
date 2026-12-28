import React from 'react';
import { Avatar, Card, Tag, Typography } from 'antd';
import AppIcon from './icons';
import { findEmployee } from '../data';

const { Title, Text } = Typography;

const TAG_PALETTE = {
  green: { bg: '#eaf7f1', color: '#22966b' },
  blue: { bg: '#edf3ff', color: '#5271c7' },
  amber: { bg: '#fff5e5', color: '#bd8128' },
  red: { bg: '#fff0ef', color: '#c85b5b' },
  purple: { bg: '#f2edfb', color: '#8566c7' },
  '': { bg: '#f1f3f6', color: '#737e8c' },
};

export function SoftTag({ color = '', children, style }) {
  const palette = TAG_PALETTE[color] || TAG_PALETTE[''];
  return (
    <Tag
      bordered={false}
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 5,
        borderRadius: 20,
        padding: '2px 8px',
        marginInlineEnd: 0,
        fontSize: 11,
        fontWeight: 600,
        lineHeight: '18px',
        background: palette.bg,
        color: palette.color,
        whiteSpace: 'nowrap',
        ...style,
      }}
    >
      {children}
    </Tag>
  );
}

export function PlainTag({ children }) {
  return (
    <Tag bordered={false} style={{ marginInlineEnd: 0, background: '#f4f5f7', color: '#798391', borderRadius: 5, fontSize: 11 }}>
      {children}
    </Tag>
  );
}

export const AVATAR_TONES = {
  blue: { bg: '#eef1fb', color: '#6475bd' },
  green: { bg: '#eaf6f0', color: '#4f9b79' },
  purple: { bg: '#f1edfa', color: '#8668be' },
  amber: { bg: '#fff4e6', color: '#b98741' },
  rose: { bg: '#fff0f0', color: '#bb7474' },
};

export function Person({ id, withRole = true, size = 32, roleText }) {
  const p = findEmployee(id);
  const tone = AVATAR_TONES[p.color] || AVATAR_TONES.blue;
  return (
    <div className="person">
      <Avatar
        shape="square"
        size={size}
        style={{
          background: tone.bg,
          color: tone.color,
          borderRadius: size >= 36 ? 11 : 9,
          fontWeight: 700,
          fontSize: size >= 36 ? 13 : 12,
          flex: '0 0 auto',
        }}
      >
        {p.initial}
      </Avatar>
      <div style={{ minWidth: 0 }}>
        <div className="person-name">{p.name}</div>
        {withRole && <div className="person-role">{roleText || p.title}</div>}
      </div>
    </div>
  );
}

export function PageHeader({ title, desc, actions, eyebrow = 'MAESTRO WORKSPACE' }) {
  return (
    <div className="page-head">
      <div style={{ minWidth: 0, flex: 1 }}>
        <div className="eyebrow">{eyebrow}</div>
        <Title level={3} className="page-title">
          {title}
        </Title>
        <div className="page-desc">{desc}</div>
      </div>
      {actions && <div className="head-actions">{actions}</div>}
    </div>
  );
}

export function StatCard({ label, value, foot, icon }) {
  return (
    <Card className="stat-card" styles={{ body: { padding: '16px 18px' } }}>
      <div className="between">
        <Text className="stat-label">{label}</Text>
        <div className="stat-icon">
          <AppIcon name={icon} />
        </div>
      </div>
      <div className="stat-value">{value}</div>
      <div className="stat-foot">{foot}</div>
    </Card>
  );
}

export function SectionHead({ title, sub, extra }) {
  return (
    <div className="between" style={{ alignItems: 'flex-start' }}>
      <div>
        <div className="section-title">{title}</div>
        {sub && <div className="section-sub">{sub}</div>}
      </div>
      {extra}
    </div>
  );
}

export function Field({ label, children }) {
  return (
    <div className="field">
      <div className="field-label">{label}</div>
      <div className="field-value">{children}</div>
    </div>
  );
}

export function InfoBox({ children }) {
  return <div className="inspector-box">{children}</div>;
}
