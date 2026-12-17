"""Keep two model assignments on one player through seeks and isolated edits."""
from pathlib import Path
import sys
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here))
exec((here/'held_weapon_check.py').read_text().split('try:\n    names=')[0])
def state(weapon,label):
    i=next(i for i,r in enumerate(catalog,1) if r['weapon']==weapon and r['label']==label)
    value=run('paint_state '+str(i));assert f'selected={i} ' in value,value
    return value
def color(im):
    r,g,b=im[470:610,300:560].astype(np.int16).transpose(2,0,1)
    return int(((b>r+18)&(b>g+9)).sum()),int(((r>g+30)&(g>b+15)).sum())
try:
    ask('hideconsole');run('menu hide');ask('demo_timescale .5');run(greg)
    run('finish default');run('knife Karambit');finish('KARAMBIT','Fade');finish('DEAGLE','Blaze')
    seek(*knife);k1=grab();print(state('KARAMBIT','Fade'),flush=True)
    seek(*pistol);g1=grab();print(state('DEAGLE','Blaze'),flush=True)
    finish('DEAGLE','Blue Ply');g2=grab()
    seek(*knife);k2=grab();print(state('KARAMBIT','Fade'),flush=True)
    seek(*pistol);g3=grab();print(state('DEAGLE','Blue Ply'),flush=True)
    names=re.findall(r'(\d+):([^,]+)',run('players'))
    other=next(i for i,n in names if n.strip()!='Greg')
    run('target '+other);finish('DEAGLE','Blaze');g4=grab()
    run('finish default');run(greg);print(state('DEAGLE','Blue Ply'),flush=True)
    # Replayed player poses are not pixel-identical. Check the blade silhouette
    # and the finish's colour signal; reserve exact deltas for the same pause.
    print('knife silhouettes:',match(k1,True),match(k2,True),flush=True)
    colors=list(map(color,(g1,g2,g3)))
    values=dict(deagle_changed=diff(g1,g2),seek_pose_delta=diff(g2,g3),other_isolated=diff(g3,g4))
    save('independent-native',[(k1,k2,k1),(g1,g2,g3),(g3,g4,g3)])
    print(values,'blue / flame:',colors,flush=True)
    assert values['deagle_changed']>max(200,4*values['other_isolated']),values
    assert min(colors[1][0],colors[2][0])>colors[0][0]+500,colors
    assert colors[0][1]>max(colors[1][1],colors[2][1])+200,colors
    assert abs(colors[1][0]-colors[2][0])<max(colors[1][0],colors[2][0])*.25,colors
finally:
    run(greg);run('finish default');run('knife default');run('target 0')
    ask('mirv_input end');ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1');s.close()
