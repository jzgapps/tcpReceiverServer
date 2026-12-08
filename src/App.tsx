import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

type Config = { ip: string; port: number };
type Estado = 'detenido' | 'conectando' | 'escuchando' | 'error';

export default function App() {
  const [version, setVersion] = useState('');
  const [localIp, setLocalIp] = useState('');
  const [ipInput, setIpInput] = useState('0.0.0.0');
  const [portInput, setPortInput] = useState('57892');
  const [estado, setEstado] = useState<Estado>('detenido');
  const [status, setStatus] = useState<string>('Detenido');
  const [historial, setHistorial] = useState<Array<{ hora: string; texto: string }>>([]);

  useEffect(() => {
    let disposed = false;
    const un: Array<() => void> = [];

    (async () => {
      setVersion(await invoke<string>('get_version').catch(() => ''));

      const c = await invoke<Config>('get_config').catch(() => ({ ip: '0.0.0.0', port: 57892 }));
      const ip = await invoke<string>('get_local_ip').catch(() => '');
      const bound = await invoke<string | null>('get_status').catch(() => null);
      if (disposed) return;
      setLocalIp(ip);
      setIpInput(c.ip || '0.0.0.0');
      setPortInput(String(c.port || 57892));
      // El listener arranca antes de que React se suscriba a los eventos:
      // recuperamos el estado real al montar.
      if (bound) {
        setEstado('escuchando');
        setStatus(`Escuchando en ${bound}`);
      }

      un.push(
        await listen<{ port: number; ip: string }>('tcp:listening', (e) => {
          setEstado('escuchando');
          setStatus(`Escuchando en ${e.payload.ip}:${e.payload.port}`);
          setPortInput(String(e.payload.port));
        })
      );
      un.push(
        await listen<{ text: string }>('tcp:received', (e) => {
          const hora = new Date().toLocaleTimeString('es-CO', { hour12: false });
          setHistorial((h) => [{ hora, texto: e.payload.text }, ...h].slice(0, 50));
        })
      );
      un.push(
        await listen<{ message: string }>('tcp:error', (e) => {
          setEstado('error');
          setStatus('Error: ' + e.payload.message);
        })
      );
    })();

    return () => {
      disposed = true;
      un.forEach((f) => f());
    };
  }, []);

  const connect = async () => {
    const ip = ipInput.trim() || '0.0.0.0';
    const port = Number(portInput) || 57892;
    setEstado('conectando');
    setStatus('Conectando…');
    try {
      await invoke('set_config', { ip, port });
      await invoke('restart_server');
    } catch (e) {
      setEstado('error');
      setStatus('Error: ' + String(e));
    }
  };

  const estadoLabel = {
    detenido: 'Detenido',
    conectando: 'Conectando…',
    escuchando: 'Escuchando',
    error: 'Error',
  }[estado];

  return (
    <div className="app">
      <header className="header">
        <div className="brand">
          <span className="logo" aria-hidden>
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
              <path d="M5 12.5a7 7 0 0 1 14 0" />
              <path d="M8.5 15a3.5 3.5 0 0 1 7 0" />
              <circle cx="12" cy="18.5" r="1.4" fill="currentColor" stroke="none" />
            </svg>
          </span>
          <div>
            <h1>tcpReceiverServer</h1>
            <p className="subtitle">Recibe datos por WiFi y los pega en el cursor activo</p>
          </div>
        </div>
        <span className="version">v{version || '…'}</span>
      </header>

      <section className="panel">
        <div className="panel-title">Conexión</div>
        <div className="fields">
          <label className="field field-ip">
            <span>IP de escucha</span>
            <input value={ipInput} onChange={(e) => setIpInput(e.target.value)} spellCheck={false} />
            <small>
              {localIp ? `Tu IP local: ${localIp}` : '0.0.0.0 = todas las interfaces'}
            </small>
          </label>
          <label className="field field-port">
            <span>Puerto</span>
            <input value={portInput} onChange={(e) => setPortInput(e.target.value)} inputMode="numeric" />
            <small>Default 57892</small>
          </label>
          <button className="btn-connect" onClick={connect} disabled={estado === 'conectando'}>
            {estado === 'escuchando' ? 'Reconectar' : 'Conectar'}
          </button>
        </div>
      </section>

      <section className={`status status-${estado}`}>
        <span className="led" aria-hidden />
        <div>
          <div className="status-label">{estadoLabel}</div>
          <div className="status-detail">{status}</div>
        </div>
      </section>

      <section className="panel">
        <div className="panel-title">Historial de lecturas</div>
        {historial.length === 0 ? (
          <div className="received">—</div>
        ) : (
          <ul className="historial">
            {historial.map((e, i) => (
              <li key={`${e.hora}-${i}`}>
                <span className="hora">{e.hora}</span>
                <span className="texto">{e.texto}</span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <footer className="footer">
        Al cerrar la ventana la app queda en la bandeja del sistema y sigue escuchando.
      </footer>
    </div>
  );
}
