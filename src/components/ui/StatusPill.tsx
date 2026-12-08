import type { InstanceStatus } from '../../types';

const LABEL: Record<InstanceStatus, string> = {
  stopped: '已停止',
  installing: '安装中',
  starting: '启动中',
  running: '运行中',
  stopping: '停止中',
  error: '异常',
};

export function StatusPill({ status }: { status: InstanceStatus }) {
  return (
    <span className={`status-pill ${status}`}>
      <i />
      {LABEL[status]}
    </span>
  );
}
