const KEY = 'car_todo_token';
export function setToken(t: string) { localStorage.setItem(KEY, t); }
export function getToken(): string | null { return localStorage.getItem(KEY); }
export function clearToken() { localStorage.removeItem(KEY); }
