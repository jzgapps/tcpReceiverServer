import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

type Config = { ip: string; port: number };

export default function App() {
  const [config, setConfig] = useState<Config>({ ip: '', port: 57892 });
  const [status, setStatus] = useState<string>('Detenido');
  const [received, setReceived] = useState<string>('');
  const [portInput, setPortInput] = useState('57892');

  useEffect(() => {
    (async () => {
      const ip = await invoke<string>('get_local_ip');
      setConfig((c) => ({ ...c, ip }));

      const unListen = await listen<{ port: number; ip: string }>('tcp:listening', (e) => {
        setStatus(`Escuchando en ${e.payload.ip}:${e.payload.port}`);
        setConfig((c) => ({ ...c, port: e.payload.port, ip: e.payload.ip }));
      });

      const unRecv = await listen<{ text: string }>('tcp:received', (e) => {
        setReceived(e.payload.text);
      });

      const unErr = await listen<{ message: string }>('tcp:error', (e) => {
        setStatus('Error: ' + e.payload.message);
      });

      return () => {
        unListen();
        unRecv();
        unErr();
      };
    })();
  }, []);

  const load = async () => {
    const c = await invoke<Config>('get_config');
    setConfig(c);
    setPortInput(String(c.port));
  };

  const save = async () => {
    const next: Config = { ip: config.ip, port: Number(portInput) || 57892 };
    await invoke('set_config', next);
    await invoke('restart_server');
    setConfig(next);
    setStatus('Reiniciando servidor…');
  };

  useEffect(() => {
    load();
  }, []);

  return (
    <div style={{ fontFamily: 'system-ui, sans-serif', padding: 24, maxWidth: 560 }}>
      <h1>tcpReceiverServer</h1>
      <p>Servidor TCP que pega lo recibido en la aplicación con la ventana activa.</p>

      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginBottom: 16 }}>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          IP de escucha
          <input
            value={config.ip}
            readOnly
            style={{ padding: 6 }}
          />
          <small style={{ color: '#666' }}>0.0.0.0 = todas las interfaces</small>
        </label>
        <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          Puerto
          <input
            value={portInput}
            onChange={(e) => setPortInput(e.target.value)}
            style={{ padding: 6, width: 90 }}
          />
        </label>
        <button onClick={save} style={{ padding: '7px 14px', alignSelf: 'end' }}>
          Guardar
        </button>
      </div>

      <div style={{ marginBottom: 12 }}>
        <strong>Estado:</strong> {status}
      </div>

      <div style={{ marginBottom: 12, padding: 10, background: '#f5f5f5', borderRadius: 6 }}>
        <strong>Último texto recibido:</strong>
        <div style={{ whiteSpace: 'pre-wrap', wordBreak: 'break-word', marginTop: 6 }}>
          {received || '(ninguno)'}
        </div>
      </div>

      <p style={{ color: '#666', fontSize: 12 }}>
        Al cerrar la ventana la app queda en la bandeja del sistema y sigue escuchando.
      </p>
    </div>
  );
}
