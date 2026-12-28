import { describe, expect, it } from 'vitest';
import { folderAround, insideFolder, nameFromAddress } from './folders';

describe('folders', () => {
  it.each([
    ['D:\\Projects', 'app', 'D:\\Projects\\app'],
    ['D:\\', 'app', 'D:\\app'],
    ['/home/me/', 'app', '/home/me/app'],
    ['/', 'app', '/app'],
  ])('puts a folder inside %s', (parent, name, expected) => {
    expect(insideFolder(parent, name)).toBe(expected);
  });

  it.each([
    ['D:\\Projects\\app', 'D:\\Projects'],
    ['D:\\app', 'D:\\'],
    ['/home/me/app/', '/home/me'],
    ['/app', '/'],
    ['app', ''],
  ])('finds the folder around %s', (folder, expected) => {
    expect(folderAround(folder)).toBe(expected);
  });

  it.each([
    ['https://github.com/team/app.git', 'app'],
    [' https://github.com/team/app/ ', 'app'],
    ['git@github.com:team/app.git', 'app'],
    ['git@host:app.git', 'app'],
    ['D:\\Projects\\app\\.git', 'app'],
    ['/srv/app.git/', 'app'],
    ['', ''],
  ])('names the folder of %s', (address, expected) => {
    expect(nameFromAddress(address)).toBe(expected);
  });
});
