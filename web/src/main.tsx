import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import GuestPage from './components/GuestPage.tsx'

// /invite: a guest of an invite link, never the account's page.
const guest = window.location.pathname === '/invite'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {guest ? <GuestPage /> : <App />}
  </StrictMode>,
)
