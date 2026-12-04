import client from './client';
export type Todo = { id: number; title: string; completed: boolean; created_at?: string };
export type AuthResponse = { token: string; user: { id: number; email: string } };

export const login = (email: string, password: string) =>
  client.post<AuthResponse>('/api/auth/login', { email, password }).then(r => r.data);

export const register = (email: string, password: string) =>
  client.post<AuthResponse>('/api/auth/register', { email, password }).then(r => r.data);

export const revokeSession = () => client.post('/api/auth/logout');

export const listTodos = () => client.get<Todo[]>('/api/todos').then(r => r.data);
export const createTodo = (title: string) => client.post<Todo>('/api/todos', { title }).then(r => r.data);
export const toggleTodo = (id: number) => client.put<Todo>(`/api/todos/${id}/toggle`).then(r => r.data);
