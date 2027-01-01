"""Build unpacked, browser-specific MV3 extensions from one background script."""
from pathlib import Path
import json,shutil
base=Path(__file__).resolve().parent
for family in ('firefox','chromium'):
    dest=base/family
    dest.mkdir(exist_ok=True)
    manifest={
        'manifest_version':3,'name':'Lumina','version':'1.3.0',
        'description':'Play a video in Lumina, add it to the queue or save it for later.',
        'icons':{'256':'icon.png'},'action':{'default_title':'Lumina','default_icon':'icon.png'},
        'permissions':['activeTab','contextMenus','scripting','nativeMessaging'],
    }
    if family=='firefox':
        manifest['background']={'scripts':['background.js']}
        manifest['browser_specific_settings'] = {
            'gecko': {
                'id': 'lumina@xronni.github.io',
                'strict_min_version': '140.0',
                'data_collection_permissions': {'required': ['none']},
            },
            # Firefox Android introduced the data permission key in 142.
            'gecko_android': {'strict_min_version': '142.0'},
        }
    else:
        manifest['background']={'service_worker':'background.js'}
        manifest['key']=(base/'chromium.pub').read_text().strip()
    (dest/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    for file in ('background.js','open.html','open.js'):
        shutil.copyfile(base/file,dest/file)
    shutil.copyfile(base.parent/'assets/icon-256.png',dest/'icon.png')
