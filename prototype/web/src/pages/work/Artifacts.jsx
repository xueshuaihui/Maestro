import React from 'react';
import { Button, Card } from 'antd';
import { SoftTag } from '../../components/ui';
import { useApp } from '../../context';
import { ARTIFACTS } from '../../data';

export default function Artifacts() {
  const { act } = useApp();

  return (
    <div>
      <div className="toolbar">
        <div>
          <div className="section-title">工作项交付成果</div>
          <div className="section-sub">产物与生成它的员工、任务、执行记录保持关联。</div>
        </div>
        <Button onClick={() => act('uploadArtifact')}>↑ 上传文件</Button>
      </div>

      <Card styles={{ body: { padding: 17 } }}>
        {ARTIFACTS.map((item) => (
          <div className="artifact-row" key={item.name}>
            <div className={`file-icon ${item.tone === 'orange' ? 'orange' : item.tone === 'green' ? 'green' : ''}`}>
              {item.icon}
            </div>
            <div className="file-meta">
              <div className="file-name">{item.name}</div>
              <div className="file-desc">{item.desc}</div>
            </div>
            <SoftTag color={item.statusColor}>{item.status}</SoftTag>
            {item.action && (
              <Button type="link" className="link-btn" onClick={() => act('previewArtifact')}>
                {item.action}
              </Button>
            )}
          </div>
        ))}
      </Card>
    </div>
  );
}
