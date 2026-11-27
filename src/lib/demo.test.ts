import { describe, expect, it } from 'vitest';
import { demoApi } from './demo';

describe('浏览器预览数据', () => {
  it('提供一致的实例与版本目录', async () => {
    const dashboard = await demoApi.dashboard();
    expect(dashboard.instances.length).toBeGreaterThan(0);
    expect(dashboard.versions.map((item) => item.id)).toContain('mysql-8.4.0');
    expect(dashboard.settings.dataRoot).toBeTruthy();
  });
});
