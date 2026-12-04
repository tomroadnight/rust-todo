import React from 'react';
import { Box, List, ListItem, ListItemText, IconButton, Typography, Button } from '@mui/material';
import CheckCircleIcon from '@mui/icons-material/CheckCircle';
import { Todo } from '../api/todos';

export default function TodoList({ todos, onToggle, onFocusAdd }: { todos: Todo[]; onToggle: (id: number) => void; onFocusAdd?: () => void }) {
  if (!todos.length) {
    return (
      <Box sx={{ p: 3, textAlign: 'center', color: 'text.secondary' }}>
        <Typography variant="body1">No todos yet.</Typography>
        <Typography variant="body2" sx={{ mb: 2 }}>Add your first garage task to get started.</Typography>
        {onFocusAdd ? (
          <Button variant="contained" size="small" onClick={onFocusAdd}>Add your first task</Button>
        ) : null}
      </Box>
    );
  }

  return (
    <List>
      {todos.map(t => (
        <ListItem key={t.id} secondaryAction={
          <IconButton edge="end" onClick={() => onToggle(t.id)} aria-label="toggle">
            <CheckCircleIcon color={t.completed ? 'primary' : 'disabled'} />
          </IconButton>
        }>
          <ListItemText primary={t.title} secondary={t.completed ? 'Done' : ''} />
        </ListItem>
      ))}
    </List>
  );
}
