import React from 'react';
import { AppBar, Toolbar, Typography, Avatar } from '@mui/material';
import DirectionsCarIcon from '@mui/icons-material/DirectionsCar';

export default function Header() {
  return (
    <AppBar position="static" color="transparent" elevation={0}>
      <Toolbar>
        <Avatar sx={{ bgcolor: '#0b5cff', mr: 2 }}><DirectionsCarIcon /></Avatar>
        <Typography variant="h6">Garage GT — Car Todos</Typography>
      </Toolbar>
    </AppBar>
  );
}
