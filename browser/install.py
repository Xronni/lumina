"""Register a per-user Native Messaging host for the local Lumina build."""
import argparse, base64, hashlib, json, os, shlex, shutil
from pathlib import Path
parser=argparse.ArgumentParser()
parser.add_argument('--remove', action='store_true')
parser.add_argument('--binary',type=Path,default=Path.home()/'.local/bin/lumina')
args=parser.parse_args()
base=Path(__file__).resolve().parent
name='io.github.xronni.lumina'
key=base64.b64decode((base/'chromium.pub').read_text())
extension_id=''.join(chr(97+int(c,16)) for c in hashlib.sha256(key).hexdigest()[:32])
home=Path.home()
config=Path(os.environ.get('XDG_CONFIG_HOME') or home/'.config')
root=home/'.local/share/lumina/browser'
host=root/'native-host'
paths=[home/'.mozilla/native-messaging-hosts']+[config/browser/'NativeMessagingHosts' for browser in ['google-chrome','chromium','BraveSoftware/Brave-Browser','microsoft-edge']]
if not args.remove:
    binary=args.binary.expanduser().resolve()
    if not binary.is_file() or not os.access(binary,os.X_OK):
        parser.error('Install Lumina first or provide --binary /absolute/path/to/lumina')
    root.mkdir(exist_ok=True,parents=True)
    host.write_text('#!/bin/sh\nexec '+shlex.quote(str(binary))+' --native\n')
    host.chmod(0o700)
    for family in ['chromium','firefox']:
        shutil.copytree(base/family,root/family,dirs_exist_ok=True)
        print(root/family)
for i,directory in enumerate(paths):
    path=directory/(name+'.json')
    if args.remove:
        path.unlink(missing_ok=True)
        continue
    directory.mkdir(exist_ok=True,parents=True)
    manifest={'name':name,'description':'Lumina player','type':'stdio','path':str(host)}
    if i==0:manifest['allowed_extensions']=['lumina@xronni.github.io']
    else:manifest['allowed_origins']=['chrome-extension://'+extension_id+'/']
    path.write_text(json.dumps(manifest,indent=2)+'\n')
if args.remove:
    host.unlink(missing_ok=True)
    for family in ['chromium','firefox']:
        for file in ['manifest.json','icon.png','background.js','open.html','open.js']:
            (root/family/file).unlink(missing_ok=True)
