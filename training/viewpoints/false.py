import sys;b=sys.argv[1];sys.argv=['x',b];exec(open('view.py').read().split("if __name__")[0])
lab=np.load('lab3.npy');t=np.arange(len(w))%5==0
NAMES='palm V fist up down phone horns three'.split()
q=[(y,p,r) for y in(-30,0,30) for p in(-20,0,20) for r in(-90,-60,-30,0,30,60,90)]
o=np.array([(lambda s:np.bincount(np.where(s.max(1)>.88,s.argmax(1),0),minlength=9))(net(turn(w[(lab==0)&t],*v)[...,:2])) for v in q]).sum(0)
print(b.split('/')[-1],'hands that show nothing, seen from 63 sides: taken for',{n:round(100*c/o.sum(),2) for n,c in zip(NAMES,o[1:])},'%')
for c,n,rolls in((6,'phone',(-90,-60,-30,0,30,60,90)),(7,'horns',(-30,0,30)),(8,'three',(-30,0,30)),(1,'palm',(-20,0,20)),(2,'V',(-30,0,30)),(3,'fist',(-30,0,30))):
    p=w[(lab==c)&t];print('  ',n,len(p),'unseen hands, front %.0f, from the side or above %.0f'%(100*np.mean([(net(turn(p,0,0,r)[...,:2])[:,c]>.88).mean() for r in rolls]),100*np.mean([(net(turn(p,y,k,r)[...,:2])[:,c]>.88).mean() for r in rolls for y,k in((-30,0),(30,0),(0,-25),(0,25))])))
