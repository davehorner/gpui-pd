"""Local static hosting with gzip and cache revalidation. No build tools needed."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import argparse

class Handler(SimpleHTTPRequestHandler):
    extensions_map={**SimpleHTTPRequestHandler.extensions_map,'.wasm':'application/wasm','.js':'text/javascript'}
    def end_headers(self):
        self.send_header('Cache-Control','no-cache')
        super().end_headers()
    def send_head(self):
        # A rebuilt distribution can preserve source timestamps while changing
        # content, so the local preview must not reuse an older generated HTML.
        if 'If-Modified-Since' in self.headers:
            del self.headers['If-Modified-Since']
        path=Path(self.translate_path(self.path))
        compressed=path.with_name(path.name+'.gz')
        if path.is_file() and compressed.is_file() and 'gzip' in self.headers.get('Accept-Encoding',''):
            stream=compressed.open('rb')
            self.send_response(200)
            self.send_header('Content-Type',self.guess_type(str(path)))
            self.send_header('Content-Encoding','gzip')
            self.send_header('Vary','Accept-Encoding')
            self.send_header('Content-Length',str(compressed.stat().st_size))
            self.end_headers()
            return stream
        return super().send_head()

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--port',type=int,default=8080)
    parser.add_argument('--bind',default='127.0.0.1')
    parser.add_argument('--directory',default=str(Path(__file__).resolve().parent.parent/'dist'))
    args=parser.parse_args()
    server=ThreadingHTTPServer((args.bind,args.port),partial(Handler,directory=args.directory))
    print(f'Serving static files at http://{args.bind}:{server.server_port} (no npm)',flush=True)
    server.serve_forever()
