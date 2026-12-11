export function sitePath(path = '') {
  return `${import.meta.env.BASE_URL.replace(/\/$/, '')}/${path}`;
}

export function documentPath(slug: string, isComponent = false) {
  return sitePath(`${isComponent ? 'component/' : ''}${slug}/`);
}
