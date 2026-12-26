import { describe, expect, it } from 'vitest';
import type { AddressWay, McpMarketServer, McpSetting, ProgramWay } from '../src/api/mcp';
import { answersTo, answerTo, isAt, isComplete, isEnough, keysOf, lacks, shortAddress, usable } from '../src/lib/mcp';

const setting = (id: string, more: Partial<McpSetting> = {}): McpSetting => ({
  id,
  name: id,
  about: '',
  required: false,
  secret: false,
  default: '',
  choices: [],
  ...more,
});
const program = (settings: McpSetting[] = []): ProgramWay => ({
  kind: 'program',
  runner: 'npx',
  host: 'npmjs.org',
  moving: false,
  settings,
});
const address: AddressWay = { kind: 'address', settings: [] };
const server = (ways: McpMarketServer['ways']) => ({ ways }) as McpMarketServer;

describe('servers of the directory', () => {
  it('are filtered by where they run', () => {
    const both = server([program(), address]);
    expect(['all', 'program', 'address'].map((place) => isAt(both, place as 'all'))).toEqual([true, true, true]);
    // One that cannot be added is only among all of them.
    expect(['all', 'program', 'address'].map((place) => isAt(server([]), place as 'all'))).toEqual([true, false, false]);
  });

  it('can still be used online if a program is missing', () => {
    expect(lacks(program(), ['npx'])).toBe('npx');
    expect(lacks(program(), ['docker'])).toBeNull();
    expect(usable(server([program(), address]), ['npx'])).toEqual([address]);
    expect(usable(server([program()]), ['npx'])).toEqual([]);
  });

  it('do not claim to need no key when they only do not mention one', () => {
    const key = (required: boolean) => setting('variable.KEY', { secret: true, required });
    expect(keysOf(program([key(true), key(true), setting('variable.ZONE')]))).toEqual({ kind: 'needed', count: 2 });
    expect(keysOf(program([key(false)]))).toEqual({ kind: 'optional', count: 1 });
    expect(keysOf(address)).toEqual({ kind: 'unsaid', count: 0 });
  });
});

describe('what is typed', () => {
  it('is only searched for when it is long enough', () => {
    expect(['', 'db', 'sql', '云', '天气', 'ü'].map(isEnough)).toEqual([false, false, true, true, true, true]);
  });

  it('starts with the defaults, and an emptied field stays empty', () => {
    const settings = [setting('a', { required: true }), setting('b', { default: 'eu' })];
    const shown = (typed: Record<string, string>) => settings.map((setting) => answerTo(setting, typed));
    expect(shown({})).toEqual(['', 'eu']);
    expect(shown({ a: ' x ', b: '' })).toEqual([' x ', '']);
    expect(isComplete(settings, {})).toBe(false);
    expect(isComplete(settings, { a: ' ' })).toBe(false);
    expect(isComplete(settings, { a: 'x', b: '' })).toBe(true);
    // The service adds the defaults. An emptied field is sent, or its default would come back.
    expect(answersTo(settings, {})).toEqual({});
    expect(answersTo(settings, { a: 'x', b: '', gone: '1' })).toEqual({ a: 'x', b: '' });
  });

  it('shortens addresses only where nothing is lost', () => {
    expect(shortAddress('https://github.com/example/demo/')).toBe('github.com/example/demo');
    expect(shortAddress('http://example.com')).toBe('http://example.com');
  });
});
