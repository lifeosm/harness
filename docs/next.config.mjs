const staticExport = process.env.TARGET === 'static'

export default {
  basePath: process.env.BASE_PATH || '',
  trailingSlash: true,
  ...(staticExport && {
    output: 'export',
    distDir: 'dist',
    images: { unoptimized: true },
  }),
}
