import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/warhammer.css';
import App from './App';
import { OverlayWindow } from './components/OverlayWindow';

const isOverlayMode = document.documentElement.classList.contains('overlay-page');

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {isOverlayMode ? <OverlayWindow /> : <App />}
  </StrictMode>,
);
