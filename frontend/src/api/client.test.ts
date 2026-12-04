import { describe, it, expect, beforeEach } from 'vitest';
import { buildRequestConfig } from './client';

describe('api client auth', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('adds the bearer token when one is stored', () => {
    localStorage.setItem('car_todo_token', 'abc123');

    const result = buildRequestConfig({
      url: '/api/todos',
      method: 'post',
      headers: { 'Content-Type': 'application/json' }
    });

    expect(result.headers?.Authorization).toBe('Bearer abc123');
  });
});
