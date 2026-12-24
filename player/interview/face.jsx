const faces = [
  'interviewer',
  'designer',
  'planner',
  'models',
  'map',
  'gameplay',
  'ui',
  'vfx',
  'sfx',
  'animation',
  'testing',
];

export function Robot({ role }) {
  const face = faces.indexOf(role);
  if (face < 0) return <img className="robot" src="./banana.svg" alt="" draggable={false} />;
  return <span aria-hidden="true" className="robot" data-role={role} style={{ '--face': face }} />;
}
