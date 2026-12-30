import { describe, expect, it } from 'vitest';
import { viewportTag } from './pageScale';

describe('viewport tag', () => {
  it('is the page\'s own tag at 100 %', () => expect(viewportTag(100)).toContain('width=device-width, initial-scale=1,'));
  it('leaves the width to the scale otherwise', () => {
    expect(viewportTag(150)).toContain('initial-scale=1.5, minimum-scale=1.5, maximum-scale=1.5');
    expect(viewportTag(50)).not.toContain('width=');
  });
});
