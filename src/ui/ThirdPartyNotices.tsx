import notices from "../model/third-party-notices.json";

const all = [...notices.bundled, ...notices.cargo, ...notices.npm];

export default function ThirdPartyNotices() {
  return (
    <ul className="notices">
      {all.map((n, i) => (
        <li key={i}>{n.name} {n.version} · {n.license}</li>
      ))}
    </ul>
  );
}
