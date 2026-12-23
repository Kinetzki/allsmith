export function ChangedFiles({ files }: { files: string[] }) {
  if (files.length === 0) return null;
  return (
    <ul className="ap-files">
      {files.map((file) => (
        <li key={file}>{file}</li>
      ))}
    </ul>
  );
}
