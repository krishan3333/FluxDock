/** The application an icon belongs to, also when it stands for one window. */
export function applicationId(id: string): string {
  return id.split("|", 1)[0]!;
}
