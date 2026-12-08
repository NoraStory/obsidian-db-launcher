import type { ConnectionFormat, DatabaseKind, DbInstance } from '../types';

export const MASK = '••••••••';

export function formatsFor(kind: DatabaseKind): ConnectionFormat[] {
  if (kind === 'mysql' || kind === 'postgres') return ['uri', 'jdbc', 'cli', 'env'];
  return ['uri', 'cli', 'env'];
}

export const FORMAT_LABEL: Record<ConnectionFormat, string> = {
  uri: '连接 URI',
  jdbc: 'JDBC',
  cli: '命令行',
  env: '环境变量',
};

export function buildConnection(
  instance: DbInstance,
  password: string | null,
  format: ConnectionFormat,
): string {
  const host = '127.0.0.1';
  const port = instance.port;
  const user = instance.username;
  const secret = password ?? MASK;
  const encodedUser = encodeURIComponent(user);
  const encodedSecret = encodeURIComponent(secret);

  switch (instance.kind) {
    case 'mysql':
      if (format === 'jdbc') {
        return `jdbc:mysql://${host}:${port}/app?useSSL=false&allowPublicKeyRetrieval=true&serverTimezone=Asia/Shanghai`;
      }
      if (format === 'cli') {
        return `mysql -h ${host} -P ${port} -u ${user} -p`;
      }
      if (format === 'env') {
        return [
          `MYSQL_HOST=${host}`,
          `MYSQL_PORT=${port}`,
          `MYSQL_USER=${user}`,
          `MYSQL_PASSWORD=${secret}`,
          'MYSQL_DATABASE=app',
        ].join('\n');
      }
      return `mysql://${encodedUser}:${encodedSecret}@${host}:${port}/app`;
    case 'postgres':
      if (format === 'jdbc') {
        return `jdbc:postgresql://${host}:${port}/postgres`;
      }
      if (format === 'cli') {
        return `psql -h ${host} -p ${port} -U ${user} -d postgres`;
      }
      if (format === 'env') {
        return [
          `PGHOST=${host}`,
          `PGPORT=${port}`,
          `PGUSER=${user}`,
          `PGPASSWORD=${secret}`,
          'PGDATABASE=postgres',
        ].join('\n');
      }
      return `postgresql://${encodedUser}:${encodedSecret}@${host}:${port}/postgres`;
    case 'mongodb':
      if (format === 'cli') {
        return `mongosh "mongodb://${host}:${port}/admin" --username ${user} --password`;
      }
      if (format === 'env') {
        return [
          `MONGO_HOST=${host}`,
          `MONGO_PORT=${port}`,
          `MONGO_USER=${user}`,
          `MONGO_PASSWORD=${secret}`,
          'MONGO_DATABASE=admin',
        ].join('\n');
      }
      return `mongodb://${encodedUser}:${encodedSecret}@${host}:${port}/?authSource=admin&directConnection=true`;
    case 'redis':
      if (format === 'cli') {
        return `redis-cli -h ${host} -p ${port} -a ${secret}`;
      }
      if (format === 'env') {
        return [
          `REDIS_HOST=${host}`,
          `REDIS_PORT=${port}`,
          `REDISCLI_AUTH=${secret}`,
          'REDIS_DB=0',
        ].join('\n');
      }
      return `redis://:${encodedSecret}@${host}:${port}/0`;
  }
}
