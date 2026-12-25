import { expect, it } from 'vitest';

it('gets pictures from the internet only for texts of a project', () => {
  // A model could hide what it has read in the address of a picture.
  const files = import.meta.glob('../src/**/*.tsx', { query: '?raw', import: 'default', eager: true });
  const users = Object.entries(files).filter(([, text]) => (text as string).includes('useOnlinePictures()'));
  expect(users.map(([path]) => path.replace('../src/features/', '')).sort()).toEqual([
    'github/Home.tsx',
    'preview/Markdown.tsx',
    'wiki/PageView.tsx',
  ]);
});
