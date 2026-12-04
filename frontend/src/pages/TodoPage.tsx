import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Container, Paper, TextField, Button, Box, Alert, Stack, Typography, LinearProgress, Divider } from '@mui/material';
import TodoList from '../components/TodoList';
import { listTodos, createTodo, toggleTodo, login, register, revokeSession, Todo } from '../api/todos';
import { clearToken, getToken, setToken } from '../auth/session';

const emailPattern = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

function getPasswordStrength(password: string) {
  let score = 0;
  if (password.length >= 8) score += 1;
  if (/[A-Z]/.test(password)) score += 1;
  if (/[0-9]/.test(password)) score += 1;
  if (/[^A-Za-z0-9]/.test(password)) score += 1;

  if (!password) return { score: 0, label: 'No password', color: 'error.main', value: 0 };
  if (score <= 1) return { score, label: 'Weak', color: 'error.main', value: 25 };
  if (score === 2) return { score, label: 'Fair', color: 'warning.main', value: 50 };
  if (score === 3) return { score, label: 'Good', color: 'info.main', value: 75 };
  return { score, label: 'Strong', color: 'success.main', value: 100 };
}

export default function TodoPage() {
  const [todos, setTodos] = useState<Todo[]>([]);
  const [title, setTitle] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [userEmail, setUserEmail] = useState('');
  const [authError, setAuthError] = useState('');
  const [authNotice, setAuthNotice] = useState('');
  const [touched, setTouched] = useState({ email: false, password: false });
  const [authed, setAuthed] = useState(Boolean(getToken()));
  const titleInputRef = useRef<HTMLInputElement | null>(null);

  const passwordStrength = useMemo(() => getPasswordStrength(password), [password]);

  const emailError = touched.email && (!email.trim() || !emailPattern.test(email.trim())) ? 'Enter a valid email address.' : '';
  const passwordError = touched.password && password.length < 12 ? 'Use at least 12 characters.' : '';

  async function load() {
    const token = getToken();
    if (!token) {
      setTodos([]);
      setAuthed(false);
      return;
    }

    try {
      const data = await listTodos();
      setTodos(data);
      setAuthed(true);
    } catch {
      setTodos([]);
      setAuthed(false);
    }
  }

  useEffect(() => { if (getToken()) load(); }, []);

  useEffect(() => {
    if (authed && !todos.length && titleInputRef.current) {
      titleInputRef.current.focus();
    }
  }, [authed, todos.length]);

  async function submitAuth(mode: 'login' | 'register') {
    const trimmedEmail = email.trim();
    const emailIsValid = Boolean(trimmedEmail) && emailPattern.test(trimmedEmail);
    const passwordIsValid = password.length >= 12;

    setTouched({ email: true, password: true });

    if (!emailIsValid || !passwordIsValid) {
      setAuthError('Please fix the highlighted fields before continuing.');
      return;
    }

    try {
      const result = mode === 'login'
        ? await login(trimmedEmail, password)
        : await register(trimmedEmail, password);

      setToken(result.token);
      setUserEmail(trimmedEmail);
      setEmail('');
      setPassword('');
      setTouched({ email: false, password: false });
      setAuthError('');
      setAuthNotice(mode === 'login' ? 'Signed in successfully.' : 'Account created successfully.');
      setAuthed(true);
      await load();
    } catch (err: any) {
      setAuthError(err?.response?.data?.error || 'Authentication failed.');
    }
  }

  async function onAdd(e?: React.FormEvent) {
    e?.preventDefault();
    if (!title.trim()) return;
    await createTodo(title.trim());
    setTitle('');
    await load();
  }

  async function onToggle(id: number) {
    await toggleTodo(id);
    await load();
  }

  async function onLogout() {
    let revoked = true;
    try {
      await revokeSession();
    } catch {
      revoked = false;
    }
    clearToken();
    setUserEmail('');
    setAuthNotice(revoked ? 'You have been signed out.' : '');
    setAuthError(revoked
      ? ''
      : 'This browser was signed out, but the server could not revoke the token. It will remain valid until it expires.');
    setAuthed(false);
    setTodos([]);
    setTitle('');
  }

  return (
    <Container maxWidth="md">
      {!authed ? (
        <Paper sx={{ p: 2, mt: 2 }}>
          <Stack spacing={2}>
            <Box>
              <Typography variant="h6" gutterBottom>Welcome</Typography>
              <Typography variant="body2" color="text.secondary">Sign in to manage your garage todo list.</Typography>
            </Box>
            {authNotice && <Alert severity="success">{authNotice}</Alert>}
            <TextField
              label="Email"
              type="email"
              value={email}
              error={Boolean(emailError)}
              helperText={emailError || ' '}
              onBlur={() => setTouched(t => ({ ...t, email: true }))}
              onChange={e => { setEmail(e.target.value); if (authError) setAuthError(''); }}
            />
            <TextField
              label="Password"
              type="password"
              value={password}
              error={Boolean(passwordError)}
              helperText={passwordError || ' '}
              onBlur={() => setTouched(t => ({ ...t, password: true }))}
              onChange={e => { setPassword(e.target.value); if (authError) setAuthError(''); }}
            />
            {password && (
              <Box>
                <Box display="flex" justifyContent="space-between" alignItems="center" mb={0.5}>
                  <Typography variant="caption" color="text.secondary">Password strength</Typography>
                  <Typography variant="caption" sx={{ color: passwordStrength.color, fontWeight: 600 }}>{passwordStrength.label}</Typography>
                </Box>
                <LinearProgress variant="determinate" value={passwordStrength.value} sx={{ height: 8, borderRadius: 999, '& .MuiLinearProgress-bar': { backgroundColor: passwordStrength.color } }} />
              </Box>
            )}
            {authError && <Alert severity="error">{authError}</Alert>}
            <Box display="flex" gap={1}>
              <Button fullWidth variant="contained" onClick={() => submitAuth('login')}>Log in</Button>
              <Button fullWidth variant="outlined" onClick={() => submitAuth('register')}>Register</Button>
            </Box>
          </Stack>
        </Paper>
      ) : (
        <Paper sx={{ p: 2, mt: 2 }}>
          <Box display="flex" justifyContent="space-between" alignItems="center" gap={1} mb={2}>
            <Box>
              <Typography variant="subtitle1" sx={{ fontWeight: 700 }}>Garage list</Typography>
              <Typography variant="caption" color="text.secondary">Signed in as {userEmail || 'your account'}</Typography>
            </Box>
            <Button color="inherit" variant="outlined" onClick={onLogout}>Log out</Button>
          </Box>
          {authNotice && <Alert severity="success" sx={{ mb: 2 }}>{authNotice}</Alert>}
          <Divider sx={{ mb: 2 }} />
          <form onSubmit={onAdd}>
            <Box display="flex" gap={1}>
              <TextField inputRef={titleInputRef} fullWidth value={title} onChange={e => setTitle(e.target.value)} placeholder="e.g., change oil" />
              <Button type="submit" variant="contained">Add</Button>
            </Box>
          </form>
          <Box mt={2}><TodoList todos={todos} onToggle={onToggle} onFocusAdd={() => titleInputRef.current?.focus()} /></Box>
        </Paper>
      )}
    </Container>
  );
}
