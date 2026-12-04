import axios, { InternalAxiosRequestConfig } from 'axios';
import { getToken } from '../auth/session';

export function buildRequestConfig(config: InternalAxiosRequestConfig) {
  const token = getToken();
  if (token) {
    config.headers = config.headers ?? {};
    config.headers.Authorization = `Bearer ${token}`;
  }
  return config;
}

const client = axios.create({
  baseURL: '/',
  headers: {
    'Content-Type': 'application/json'
  }
});

client.interceptors.request.use((config) => buildRequestConfig(config));
client.interceptors.response.use(
  response => response,
  error => {
    if (error.response?.status === 401) {
      localStorage.removeItem('car_todo_token');
    }
    return Promise.reject(error);
  }
);

export default client;
