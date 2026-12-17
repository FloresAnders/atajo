import { Icon } from "../../components/icons";

interface EmptyStateProps {
  onCreate: () => void;
}

export function EmptyState({ onCreate }: EmptyStateProps) {
  return (
    <div className="empty-state">
      <div className="empty-orb">
        <Icon name="bolt" size={30} />
      </div>
      <h2>Tu primer atajo empieza acá</h2>
      <p>
        Armá una automatización con un disparador y los pasos que quieras. Sin escribir código ni JSON.
      </p>
      <div className="empty-ideas">
        <span className="idea-chip">
          <Icon name="keyboard" size={15} /> Ctrl+Alt+K escribe tu firma
        </span>
        <span className="idea-chip">
          <Icon name="text" size={15} /> «gracias» se vuelve tu mensaje de cierre
        </span>
        <span className="idea-chip">
          <Icon name="globe" size={15} /> Un atajo abre tu correo
        </span>
      </div>
      <button type="button" className="btn btn-primary btn-lg" onClick={onCreate}>
        <Icon name="plus" size={17} />
        Crear mi primera automatización
      </button>
    </div>
  );
}

export function NoSelection() {
  return (
    <div className="empty-state empty-state-quiet">
      <div className="empty-orb">
        <Icon name="hand" size={26} />
      </div>
      <h2>Elegí una automatización</h2>
      <p>Seleccioná una tarjeta de la izquierda para editarla, o creá una nueva con el botón +.</p>
    </div>
  );
}
