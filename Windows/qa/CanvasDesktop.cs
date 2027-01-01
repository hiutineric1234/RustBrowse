// Exercise the unmodified release build on our own inactive test desktop.
// No global input, screen capture, desktop switching or production profiles.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Net;
using System.Net.Sockets;
using System.Threading;
using System.Threading.Tasks;
using System.Collections.Concurrent;

namespace Sable.Probes {
    public sealed partial class TestDesktop {
        private delegate bool Visit(IntPtr window, IntPtr value);
        [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr h, Visit visit, IntPtr value);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
        [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr w, StringBuilder result, int n);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
        [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr parent, int id);
        [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent,IntPtr after,string name,string caption);
        [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr w,uint msg,IntPtr wp,StringBuilder lp,uint flags,uint ms,out IntPtr count);
        [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr w);
        [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr w, uint msg, IntPtr wp, IntPtr lp);
        [DllImport("user32.dll",EntryPoint="SendMessageTimeoutW",SetLastError=true)]
        static extern IntPtr SendTestPoint(IntPtr w,uint msg,IntPtr wp,IntPtr lp,uint flags,uint ms,out IntPtr result);
        [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint flags);
        [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr w, out Rect client);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect frame);
        [DllImport("user32.dll")] static extern uint GetWindowLongW(IntPtr w,int index);
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w,IntPtr after, int x,int y,int width,int height,uint flags);
        [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr ctx);
        [StructLayout(LayoutKind.Sequential)] struct Rect { public int l, t, r, b; }
        [StructLayout(LayoutKind.Sequential)] struct Pt { public int x,y; }
        [DllImport("user32.dll")] static extern IntPtr ChildWindowFromPointEx(IntPtr w,Pt point,uint flags);
        [DllImport("user32.dll")] static extern int MapWindowPoints(IntPtr from,IntPtr to,ref Pt point,uint count);
        [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr child);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr child,uint flags);
        IntPtr window;
        Child app;
        string appPath;
        bool launchedPlay;
        public uint Id {get { return app.Id; }}
        public int Width {get;private set;}
        public int Height {get;private set;}
        public double Zoom {get;private set;}
        private IntPtr OwnWindow() {
            uint pid;
            if (app.Id == 0 || window == IntPtr.Zero || GetWindowThreadProcessId(window,out pid)==0 ||
                pid != app.Id || WaitForSingleObject(app.Process,0)!=258)
                throw new InvalidOperationException("Expected our running test app");
            return window;
        }

        public void OpenApp(string exe,string directory,string args) {
            if (app.Id!=0 || desktop==IntPtr.Zero) throw new InvalidOperationException();
            if (Path.GetFileName(exe)!="Sable Canvas.exe" || !File.Exists(exe)) throw new InvalidDataException("Lab build required");
            if (args!="" && args!="--incognito" && !args.StartsWith("--open-url http://127.0.0.1:"))
                throw new InvalidDataException("Local test URL required");
            string wanted=args=="--incognito"?"SableCanvas.Incognito":"SableCanvas.Window";
            var si=new StartupInfo { Size=(uint)Marshal.SizeOf(typeof(StartupInfo)),Desktop=name };
            var cmd=new StringBuilder("\""+exe+"\" "+args);
            if (!CreateProcessW(exe,cmd,IntPtr.Zero,IntPtr.Zero,false,0,IntPtr.Zero,directory,ref si,out app))
                throw new Win32Exception();
            appPath=Path.GetFullPath(exe);
            var wait=Stopwatch.StartNew();
            while (window==IntPtr.Zero && wait.ElapsedMilliseconds<20000) {
                EnumDesktopWindows(desktop,(w,unused)=>{
                    uint pid;
                    GetWindowThreadProcessId(w,out pid);
                    if(pid==app.Id && IsWindowVisible(w)) {
                        var className=new StringBuilder(96);
                        GetClassNameW(w,className,96);
                        if(className.ToString()==wanted) { window=w; return false; }
                    }
                    return true;
                },IntPtr.Zero);
                if (WaitForSingleObject(app.Process,50)!=258)
                    throw new InvalidOperationException("Canvas exited before showing its window");
            }
            if(window==IntPtr.Zero)throw new TimeoutException("App did not show its own window");
            Rect bounds;
            IntPtr previous=SetThreadDpiAwarenessContext(new IntPtr(-4));
            try {
                if(!GetClientRect(OwnWindow(),out bounds))throw new Win32Exception();
                Zoom=GetDpiForWindow(window)/96.0;
                Width=bounds.r;
                Height=bounds.b;
            } finally { if(previous!=IntPtr.Zero) SetThreadDpiAwarenessContext(previous); }
        }

        public void TapDock(int right) {
            int x=Width-(int)Math.Round(right*Zoom), y=Height-(int)Math.Round(28*Zoom);
            if(x<0 || y<0 || right<1)throw new ArgumentOutOfRangeException();
            Tap(x,y);
        }
        public void CloseRightTab() { Tap(Width-(int)Math.Round(18*Zoom),(int)Math.Round(69*Zoom)); }
        public void DragGrip(bool middle,int delta) {
            int w=(int)Math.Round(Width/Zoom);
            int from=middle?Width/2:(int)Math.Round((Math.Min(Math.Min(320,w*16/100),w/6)+6)*Zoom);
            var window=OwnWindow();
            for(int k=0;k<=10;k++){
                int x=from+(int)Math.Round(Math.Min(k,9)*delta*Zoom/9.0);
                if(x<0||x>=Width)throw new ArgumentOutOfRangeException();
                uint msg=k==0?0x0201u:(k==10?0x0202u:0x0200u);
                if(!PostMessageW(window,msg,k==10?IntPtr.Zero:new IntPtr(1),new IntPtr(((Height/2)<<16)|x)))
                    throw new Win32Exception();
                Thread.Sleep(16);
            }
        }
        public void TapBody(double fraction,bool native) {
            Content(fraction,Height/2,native,true);
        }
        public void Player(double fraction,bool click) {
            Content(fraction,Height-(int)Math.Round(92*Zoom),true,click);
        }
        public void HoverPane(double x,double y) {
            if(!(y>0 && y<1))throw new ArgumentOutOfRangeException();
            Content(x,(int)Math.Round(y*Height),true,false);
        }
        public void AuxiliaryPlayer(bool right) {
            Content(.58,Height-(int)Math.Round(92*Zoom),true,true,right?2:3);
        }
        public void HistoryButton(bool forward) {
            Content(.5,Height/2,true,true,forward?5:4);
        }
        public void FastFollowup() {
            Content(.58,Height-(int)Math.Round(92*Zoom),true,true,1);
        }
        // Windowed WebView2 may deliver input directly to its own process.
        // Limit test messages to descendants of the exact verified browser,
        // checked against the test desktop before every cross-process send.
        bool FixtureChild(IntPtr child) {
            var parent=OwnWindow();
            uint pid;
            if (!IsChild(parent,child) || GetAncestor(child,2)!=parent ||
                GetWindowThreadProcessId(child,out pid)==0) return false;
            if (pid==app.Id) return true;
            bool ours=false;
            EnumDesktopWindows(desktop,(w,u)=>{if(w==parent)ours=true;return true;},IntPtr.Zero);
            if(!ours)return false;
            var kind=new StringBuilder(128);
            GetClassNameW(child,kind,128);
            using(var renderer=Process.GetProcessById((int)pid)) {
                return renderer.ProcessName.Equals("msedgewebview2",StringComparison.OrdinalIgnoreCase) &&
                    kind.ToString().StartsWith("Chrome_",StringComparison.Ordinal);
            }
        }
        IntPtr Surface(ref Pt p) {
            var target=OwnWindow();
            for(int i=0;i<10;i++){
                var child=ChildWindowFromPointEx(target,p,7);
                if(child==IntPtr.Zero || child==target) break;
                if(!FixtureChild(child)) throw new InvalidOperationException("Expected a fixture input surface");
                MapWindowPoints(target,child,ref p,1);
                target=child;
            }
            return target;
        }
        static IntPtr Pack(Pt p) {return new IntPtr((p.y<<16)|(p.x&65535));}
        public void DragControl(double from,double to,bool syntheticLostUp=false,bool followHitTest=false){
            var prev=SetThreadDpiAwarenessContext(new IntPtr(-4));
            try{
                var parent=OwnWindow();
                var point=new Pt{x=(int)(Width*from),y=Height/2};
                var dest=Surface(ref point);
                if(!FixtureChild(dest))throw new InvalidOperationException("No focused test child");
                if(!PostMessageW(dest,0x0200,IntPtr.Zero,Pack(point)))throw new Win32Exception();
                Thread.Sleep(50);
                if(!PostMessageW(dest,0x0201,new IntPtr(1),Pack(point)))throw new Win32Exception();
                Thread.Sleep(115);
                for(int k=1;k<=12;k++){
                    point=new Pt{x=(int)Math.Round(Width*(from+(to-from)*k/12.0)),y=Height/2};
                    if(followHitTest)dest=Surface(ref point);else MapWindowPoints(parent,dest,ref point,1);
                    if(!FixtureChild(dest) || !PostMessageW(dest,0x0200,new IntPtr(1),Pack(point)))throw new Win32Exception();
                    Thread.Sleep(15);
                }
                if(!FixtureChild(dest))throw new InvalidOperationException("Unexpected drag target");
                if(syntheticLostUp){
                    if(!PostMessageW(dest,0x001f,IntPtr.Zero,IntPtr.Zero))throw new Win32Exception();
                }else if(!PostMessageW(dest,0x0202,IntPtr.Zero,Pack(point)))throw new Win32Exception();
            }finally{if(prev!=IntPtr.Zero)SetThreadDpiAwarenessContext(prev);}
        }
        public void PageEscape(double fraction) {
            var p=new Pt{x=(int)Math.Round(fraction*Width),y=Height/2};
            var dest=Surface(ref p);
            if(!FixtureChild(dest))throw new InvalidOperationException("Expected focused child");
            Key(dest,27);
        }
        public void EnterTestDraft(double fraction) {
            int y=(int)Math.Round(Height*.675);
            Content(fraction,y,true,true);
            Thread.Sleep(120);
            var p=new Pt{x=(int)Math.Round(fraction*Width),y=y};
            var dest=Surface(ref p);
            foreach(char c in "draft"){
                if(!FixtureChild(dest) || !PostMessageW(dest,0x0102,new IntPtr(c),new IntPtr(1)))
                    throw new InvalidOperationException("Expected the test editor");
            }
        }
        public void WheelPage(double fraction) {
            var p=new Pt{x=(int)Math.Round(fraction*Width),y=Height/2};
            var dest=Surface(ref p);
            MapWindowPoints(dest,IntPtr.Zero,ref p,1);
            if(!FixtureChild(dest) || !PostMessageW(dest,0x020a,new IntPtr(120<<16),Pack(p)))
                throw new InvalidOperationException("Wheel outside the test page");
        }
        public void MoveFixture() {
            var w=OwnWindow();
            if(!GetWindowRect(w,out var frame) ||
                !SetWindowPos(w,IntPtr.Zero,frame.l+16,frame.t+12,0,0,0x15))
                throw new Win32Exception();
        }
        public void InterruptDock(int start,int end,bool unheldMove) {
            var w=OwnWindow();
            var p=new Pt{x=(int)Math.Round(start*Zoom),y=Height-(int)Math.Round(28*Zoom)};
            if(!PostMessageW(w,0x0201,new IntPtr(1),Pack(p)))throw new Win32Exception();
            Thread.Sleep(60);
            p.x=(int)Math.Round(end*Zoom);
            if(!PostMessageW(w,0x0200,new IntPtr(1),Pack(p)))throw new Win32Exception();
            Thread.Sleep(70);
            if(unheldMove && !PostMessageW(w,0x0200,IntPtr.Zero,Pack(p)))throw new Win32Exception();
        }
        void Content(double fraction,int y,bool native,bool click,int kind=0) {
            if(!(fraction>0 && fraction<1))throw new ArgumentOutOfRangeException();
            var p=new Pt{x=(int)Math.Round(fraction*Width),y=y};
            var parent=OwnWindow();
            var previous=SetThreadDpiAwarenessContext(new IntPtr(-4));
            try {
                var target=Surface(ref p);
                if(native!=(target!=parent))throw new InvalidOperationException("Wrong fixture surface");
                var point=new IntPtr((p.y<<16)|(p.x&65535));
                if(!PostMessageW(target,0x0200,IntPtr.Zero,point))throw new Win32Exception();
                if(!click)return;
                Thread.Sleep(55);
                uint down=kind==1?0x0203u:kind==2?0x0204u:kind==3?0x0207u:kind>=4?0x020bu:0x0201u;
                int side=kind==4?65536:kind==5?131072:0;
                int flags=kind==2?2:kind==3?16:kind==4?32:kind==5?64:1;
                if(!PostMessageW(target,down,new IntPtr(side|flags),point) ||
                   !PostMessageW(target,kind==1?0x0202u:down+1,new IntPtr(side),point))throw new Win32Exception();
            } finally { if(previous!=IntPtr.Zero) SetThreadDpiAwarenessContext(previous); }
        }
        public void TapChrome(int x,int y) {
            Tap((int)Math.Round(x*Zoom), (y<0?Height:0)+(int)Math.Round(y*Zoom));
        }
        public void DragChrome(int x,int y,int dx,int dy,int hold,bool cancel) {
            var parent=OwnWindow();
            for(int i=0;i<=11;i++){
                int step=Math.Min(10,i);
                int sx=(int)Math.Round((x+(dx-x)*step/10.0)*Zoom);
                int sy=(int)Math.Round(((y<0?Height:0)+y*Zoom)*(10-step)/10.0+
                                         ((dy<0?Height:0)+dy*Zoom)*step/10.0);
                if(sx<0 || sx>=Width || sy<0 || sy>=Height)throw new ArgumentOutOfRangeException();
                if(i==11 && cancel){Key(parent,27);Thread.Sleep(90);}
                if(!PostMessageW(parent,i==0?0x0201u:i==11?0x0202u:0x0200u,
                    i==11?IntPtr.Zero:new IntPtr(1),new IntPtr((sy<<16)|sx)))throw new Win32Exception();
                Thread.Sleep(i==10?hold:20);
            }
        }
        public void OpenFixtureTile() { Tap((int)Math.Round(0.58*Width),Height/2+(int)Math.Round(84*Zoom)); }
        public void ResizeClient(int physicalWidth) {
            IntPtr previous=SetThreadDpiAwarenessContext(new IntPtr(-4));
            try {
                Rect r,c;
                var w=OwnWindow();
                if(!GetWindowRect(w,out r) || !GetClientRect(w,out c) ||
                   !SetWindowPos(w,IntPtr.Zero,0,0,r.r-r.l-c.r+physicalWidth,r.b-r.t,0x16) ||
                   !GetClientRect(w,out c)) throw new Win32Exception();
                Width=c.r;
                Height=c.b;
            } finally { if(previous!=IntPtr.Zero) SetThreadDpiAwarenessContext(previous); }
        }
        private void Tap(int x, int y) {
            if(x<0 || y<0 || x>=Width || y>=Height)throw new ArgumentOutOfRangeException();
            var point=new IntPtr((y<<16)|x);
            if(!PostMessageW(OwnWindow(),0x0201,new IntPtr(1),point) ||
               !PostMessageW(OwnWindow(),0x0202,IntPtr.Zero,point))throw new Win32Exception();
        }
        private static void Key(IntPtr target,int code) {
            if(target==IntPtr.Zero || !PostMessageW(target,0x0100,new IntPtr(code),new IntPtr(1)) ||
               !PostMessageW(target,0x0101,new IntPtr(code),new IntPtr(unchecked((int)0xc0000001))))throw new Win32Exception();
        }
        public void Forward() { Key(OwnWindow(),0x75); }
        // Send messages only to children owned by this isolated process. No
        // keyboard hooks, global input, clipboard, IME or foreground changes.
        private IntPtr AddressField() {
            IntPtr w=GetDlgItem(OwnWindow(),301);
            uint pid;
            if(w==IntPtr.Zero || GetWindowThreadProcessId(w,out pid)==0 || pid!=app.Id || !IsWindowVisible(w))
                throw new InvalidOperationException("Missing fixture address field");
            return w;
        }
        private IntPtr AddressList() {
            IntPtr w=FindWindowExW(OwnWindow(),IntPtr.Zero,"Sable.FloatingTools",null);
            uint pid;
            if(w==IntPtr.Zero || GetWindowThreadProcessId(w,out pid)==0 || pid!=app.Id || !IsWindowVisible(w))
                return IntPtr.Zero;
            Rect rect;
            return GetClientRect(w,out rect) && rect.b>=90*Zoom ? w : IntPtr.Zero;
        }
        private void ClickChild(IntPtr child,int x,int y) {
            var point=new IntPtr(((int)Math.Round(y*Zoom)<<16)|(int)Math.Round(x*Zoom));
            if(child==IntPtr.Zero || !PostMessageW(child,0x0201,new IntPtr(1),point) ||
               !PostMessageW(child,0x0202,IntPtr.Zero,point))throw new InvalidOperationException("Missing fixture surface");
        }
        public bool HasSuggestions() { return AddressList()!=IntPtr.Zero; }
        public void ToggleVideoBar() { ClickChild(AddressList(),372,73); }
        Pt PreviewPoint() {
            return new Pt{x=Width-(int)Math.Round(34*Zoom),y=(int)Math.Round(166*Zoom)};
        }
        // Resolve the target before showing a panel. Deliver to that same
        // host child afterwards to exercise messages already in the queue.
        public Action CapturePreviewPress() {
            var prev=SetThreadDpiAwarenessContext(new IntPtr(-4));
            try {
                var parent=OwnWindow();
                var point=PreviewPoint();
                var child=Surface(ref point);
                if(!FixtureChild(child) || GetWindowThreadProcessId(child,out var pid)==0 || pid!=app.Id)
                    throw new InvalidOperationException("Expected the test browser's preview child");
                var lp=Pack(point);
                return () => {
                    if(OwnWindow()!=parent || !FixtureChild(child) ||
                        GetWindowThreadProcessId(child,out var current)==0 || current!=pid)
                        throw new InvalidOperationException("Preview changed while testing queued input");
                    if(!PostMessageW(child,0x0201,new IntPtr(1),lp) ||
                       !PostMessageW(child,0x0202,IntPtr.Zero,lp))throw new Win32Exception();
                };
            } finally {SetThreadDpiAwarenessContext(prev);}
        }
        public void NotifyUnderPopup(bool expectedPopup,bool belowPanel=false) {
            var owner=OwnWindow();
            var popup=AddressList();
            var point=PreviewPoint();
            if(belowPanel) {
                if(popup==IntPtr.Zero || !GetClientRect(popup,out var r))
                    throw new InvalidOperationException("Expected the test panel to be open");
                var edge=new Pt{x=r.r,y=r.b};
                MapWindowPoints(popup,owner,ref edge,1);
                point.y=edge.y+(Height-edge.y)/2;
            }
            var surface=ChildWindowFromPointEx(owner,point,7);
            if(surface==IntPtr.Zero || surface==owner || !FixtureChild(surface) ||
               (surface==popup)!=expectedPopup)
                throw new InvalidOperationException("Unexpected surface at the edge of the test panel");
            // WM_PARENTNOTIFY is sent synchronously by the OS. A simple
            // PostMessage of a button press does not generate this path.
            if(SendTestPoint(owner,0x0210,new IntPtr(0x0201),Pack(point),2,3000,out var result)==IntPtr.Zero)
                throw new Win32Exception();
        }
        public void FocusAddress() { ClickChild(AddressField(),14,8); }
        public void PickFirstSuggestion() { ClickChild(AddressList(),80,67); }
        public void TypeAddress(string draft) {
            var field=AddressField();
            if(!PostMessageW(field,0x00b1,IntPtr.Zero,new IntPtr(-1)))throw new Win32Exception();
            foreach(char unit in draft)
                if(Char.IsControl(unit) || !PostMessageW(field,0x0102,new IntPtr((int)unit),new IntPtr(1)))
                    throw new InvalidOperationException("Could not type test data");
        }
        public string Draft() {
            var text=new StringBuilder(1024);
            IntPtr count;
            if(SendMessageTimeoutW(AddressField(),0x000d,new IntPtr(text.Capacity),text,2,1500,out count)==IntPtr.Zero)
                throw new TimeoutException("Fixture address field was not responsive");
            return text.ToString();
        }
        public void DismissSuggestions() { Key(AddressField(),27); }
        public void CompleteAddress() { Key(AddressField(),9); }
        [DllImport("user32.dll",CharSet=CharSet.Unicode)]
        static extern IntPtr GetPropW(IntPtr hwnd,string name);
        public bool OwnsCompletions() {return GetPropW(AddressField(),"CangjieFlow.HostCompletion.v1")!=IntPtr.Zero;}
        public void AppendAddress(char letter) {
            if(!Char.IsAsciiLetter(letter) || !PostMessageW(AddressField(),0x0102,new IntPtr((int)letter),new IntPtr(1)))
                throw new InvalidOperationException("Could not type test letter");
        }
        public void MarkComposition(bool active) {
            // Send an uncommitted/committed notification to this fixture
            // only, without selecting or changing the user's Windows IME.
            var field=AddressField();
            int code=active ? 0x0713 : 0x0714;
            if(!PostMessageW(OwnWindow(),0x0111,new IntPtr((code<<16)|301),field))
                throw new Win32Exception();
        }
        public void SubmitLocal(string url,bool first) {
            if(!url.StartsWith("http://127.0.0.1:",StringComparison.Ordinal) || Draft()!=url)
                throw new InvalidOperationException("Only a complete loopback address may be submitted");
            if(first) {
                if(!HasSuggestions())throw new InvalidOperationException("Missing suggestions");
                Key(AddressField(),40);
            }
            Key(AddressField(),13);
        }
        public void LaunchPlay() {
            // The fixture pins only Play. Hit the icon even when labels collapse.
            Tap(Width-(int)Math.Round(60*Zoom),(int)Math.Round(26*Zoom));
            launchedPlay=true;
        }
        // Only operate on the matching staged binary on the inactive desktop
        // we created. Never search the current desktop for Play by name.
        private IntPtr PlayWindow() {
            IntPtr result=IntPtr.Zero;
            if(!launchedPlay || desktop==IntPtr.Zero)return result;
            EnumDesktopWindows(desktop,(w,unused)=>{
                var kind=new StringBuilder(96);
                GetClassNameW(w,kind,kind.Capacity);
                uint pid;
                if(kind.ToString()!="SableCanvas.Play" || GetWindowThreadProcessId(w,out pid)==0 ||
                   pid==app.Id || pid==0)return true;
                using(var proc=Process.GetProcessById((int)pid)) {
                    if(!String.Equals(proc.MainModule.FileName,appPath,StringComparison.OrdinalIgnoreCase))return true;
                }
                result=w;
                return false;
            },IntPtr.Zero);
            return result;
        }
        public bool PlayFrame(bool full) {
            var w=PlayWindow();
            if(w==IntPtr.Zero || !IsWindowVisible(w))return false;
            const uint caption=0x00c00000, thick=0x40000, maxBox=0x10000, child=0x40000000,
                       minimized=0x20000000,maximized=0x01000000,popup=0x80000000;
            uint style=GetWindowLongW(w,-16);
            const uint mask=caption|thick|maxBox|child|minimized|maximized|popup;
            return (style&mask)==(full?popup:(caption|thick|maxBox));
        }
        public void PlayF11() { Key(PlayWindow(),0x7A); }
        public bool ResizePlay() {
            var w=PlayWindow();
            var previous=SetThreadDpiAwarenessContext(new IntPtr(-4));
            try {
                Rect before,after;
                if(w==IntPtr.Zero || !GetWindowRect(w,out before))return false;
                int width=before.r-before.l-72;
                return SetWindowPos(w,IntPtr.Zero,0,0,width,before.b-before.t,0x16) &&
                       GetWindowRect(w,out after) && after.r-after.l==width && PlayFrame(false);
            } finally { if(previous!=IntPtr.Zero) SetThreadDpiAwarenessContext(previous); }
        }
        private void ClosePlay() {
            var w=PlayWindow();
            if(w!=IntPtr.Zero) {
                uint pid;
                if(GetWindowThreadProcessId(w,out pid)==0)throw new InvalidOperationException("Missing test Play process");
                using(var proc=Process.GetProcessById((int)pid)) {
                    // This process was started by Canvas. Hold its handle before
                    // closing so its exit status is still available after exit.
                    var handle=proc.Handle;
                    uint code;
                    if(!PostMessageW(w,16,IntPtr.Zero,IntPtr.Zero) || WaitForSingleObject(handle,20000)!=0 ||
                       !GetExitCodeProcess(handle,out code) || code!=0)
                        throw new InvalidOperationException("Test Play did not exit cleanly");
                }
            }
            launchedPlay=false;
        }
        public bool CaptureClient(IntPtr dc) {return PrintWindow(OwnWindow(),dc,3);}
        public void CloseApp() {
            if (app.Id==0) return;
            if(launchedPlay)ClosePlay();
            if (WaitForSingleObject(app.Process,0)==258) {
                if(window==IntPtr.Zero || !PostMessageW(OwnWindow(),16,IntPtr.Zero,IntPtr.Zero))
                    throw new InvalidOperationException("Cannot close lab window");
                if (WaitForSingleObject(app.Process,20000)!=0) throw new TimeoutException("App did not close");
            }
            uint result;
            if(!GetExitCodeProcess(app.Process,out result))throw new Win32Exception();
            CloseHandle(app.Process);CloseHandle(app.Thread);app=default(Child);window=IntPtr.Zero;
            if(result!=0)throw new InvalidDataException("Canvas exit "+result);
        }
        partial void FinishApplication() { CloseApp(); }
    }

    // Serve only generated pages on an ephemeral loopback port. Unique request
    // paths let tests distinguish actual navigations from renderer allocation.
    public sealed class Pages : IDisposable {
        readonly TcpListener listener=new TcpListener(IPAddress.Loopback,0);
        readonly ConcurrentDictionary<string,int> requests=new ConcurrentDictionary<string,int>();
        readonly ConcurrentDictionary<string,int> signals=new ConcurrentDictionary<string,int>();
        readonly TaskCompletionSource<bool> resume=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        public void ResumeTestPage(){resume.TrySetResult(true);}
        readonly Task pump;
        public string Origin {get;private set;}
        public string InputPage {get;set;}
        public Pages() {
            listener.Start();
            Origin="http://127.0.0.1:"+((IPEndPoint)listener.LocalEndpoint).Port+"/";
            pump=Task.Run(async ()=>{
                try{
                    while(true) {
                        var c=await listener.AcceptTcpClientAsync();
                        _=Task.Run(()=>Handle(c));
                    }
                }catch(SocketException){} catch(ObjectDisposedException){} catch(InvalidOperationException){}
            });
        }
        void Handle(TcpClient c) {
            using(c) try {
                c.ReceiveTimeout=3000;c.SendTimeout=3000;
                var s=c.GetStream();
                using(var r=new StreamReader(s,Encoding.ASCII,false,4096,true)){
                    var first=r.ReadLine();
                    if(first==null || !first.StartsWith("GET /"))return;
                    string path=first.Split(' ')[1].Trim('/');
                    for(int i=0;i<100 && !String.IsNullOrEmpty(r.ReadLine());i++){}
                    int n;
                    bool page=path.StartsWith("page-") && int.TryParse(path.Substring(5),out n);
                    string body=page?"<!doctype html><title>Test "+path+"</title><body style='background:#11212b;color:white'><h1>"+path+"</h1></body>":"";
                    if(path.StartsWith("event-") && path.Length<48) signals.AddOrUpdate(path,1,(_,count)=>count+1);
                    if(path=="wait-for-test-release"){
                        signals.TryAdd("event-waiting",1);
                        if(!resume.Task.Wait(9000))signals.TryAdd("event-expired",1);
                    }
                    if(path=="page-80" || path=="page-81" || path=="page-82" || path=="page-84")
                        body=Interactive(path);
                    if((path=="page-87" || path=="page-88" || path=="page-89") && InputPage!=null)body=InputPage;
                    if(path=="page-85")
                        body="<!doctype html><title>Harbour | Watch list</title><body style='margin:0;background:linear-gradient(140deg,#142e40,#152036);display:grid;place-content:center;color:white;height:100vh;font:18px Segoe UI'><div style='color:#8ce6cc;font-weight:bold'>Harbour</div><h1>Watch list</h1><div>Live from the studio</div>";
                    // A real document click followed by a redirect with a
                    // synthetic sign-in parameter. All targets are loopback.
                    if(path=="page-60" || path=="page-61") {
                        string href=path=="page-60"?"/page-61":"/authorize?code=fixture";
                        body="<!doctype html><title>Test "+path+"</title><a style='position:fixed;inset:0' href='"+href+"'>Continue</a>";
                    }
                    if(path=="authorize?code=fixture") {
                        var redirect=Encoding.ASCII.GetBytes("HTTP/1.1 302 Found\r\nLocation: /page-62\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
                        s.Write(redirect,0,redirect.Length);
                        return;
                    }
                    if(page)requests.AddOrUpdate(path,1,(_,count)=>count+1);
                    var bytes=Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: "+body.Length+"\r\n\r\n"+body);
                    s.Write(bytes,0,bytes.Length);
                }
            }catch(IOException){} catch(SocketException){}
        }
        public string[] Seen(){var k=new System.Collections.Generic.List<string>(requests.Keys);k.Sort(StringComparer.Ordinal);return k.ToArray();}
        public int TotalLoads(){int total=0;foreach(int count in requests.Values)total+=count;return total;}
        public int Loads(string name){return requests.TryGetValue(name,out var v)?v:0;}
        public int Signal(string name){return signals.TryGetValue("event-"+name,out var v)?v:0;}
        static string Interactive(string path) {
            string title=path=="page-80"?"Harbour | Video directory and upcoming programmes":
                path=="page-81"?"City lights | A night by the water - official live video stream":
                path=="page-82"?"Live chat | City lights":"Studio | Live player";
            string html=@"<!doctype html><meta name=viewport content='width=device-width'><title>"+title+@"</title>
                <style>body{margin:0;display:flex;background:#101825;color:#f3f7ff;height:100vh;font:18px Segoe UI}
                a,button{border:0;display:grid;place-items:center;flex:1;text-decoration:none;
                color:white;font:600 20px Segoe UI;background:linear-gradient(155deg,#193352,#403b71);cursor:pointer}
                a:hover,button:hover{background:#286281}video{width:100%;height:100%;object-fit:cover}
                nav{position:absolute;inset:auto 0 0;height:74px;background:#08122f;display:flex;visibility:hidden}
                nav button{font-size:16px;background:#1b334e}nav button:hover{background:#14768b}</style>
                <body><script>function mark(s){fetch('/event-'+s,{cache:'no-store'}).catch(()=>{})}</script>";
            if(path=="page-80")return html+"<a rel=opener target=_blank href='/page-81'>Open live stream</a>";
            if(path=="page-81")return html+@"<a href='#details'>More details</a>
                <button onclick=""window.open('/page-82','_blank')"">Open live chat</button>
                <script>if(window.opener)mark('opener');onhashchange=()=>mark(location.hash?'detail':'root')</script>";
            if(path=="page-82")return html+"<button onclick='window.close()'>Close chat</button>";
            return html+@"<video playsinline muted></video><nav>
                <button id=pp>Play / Pause</button><button id=vol>Volume</button><button id=fs>Full screen</button></nav>
                <script>
                const v=document.querySelector('video'),nav=document.querySelector('nav'),c=document.createElement('canvas');
                c.width=800;c.height=450;const ctx=c.getContext('2d');
                function draw(){
                    const g=ctx.createLinearGradient(0,0,800,450);
                    g.addColorStop(0,'#123e60');g.addColorStop(1,'#392359');ctx.fillStyle=g;ctx.fillRect(0,0,800,450);
                    ctx.textAlign='center';
                    ctx.fillStyle='#7be5e7';ctx.font='bold 32px Segoe UI';ctx.fillText('Studio',400,180);
                    ctx.fillStyle='white';ctx.font='22px Segoe UI';ctx.fillText('Live playback test',400,220);
                }
                draw();v.srcObject=c.captureStream(2);setInterval(draw,500);
                v.addEventListener('playing',()=>mark('playing'));v.addEventListener('pause',()=>mark('paused'));
                v.addEventListener('volumechange',()=>{
                    mark('volume'+Math.round(v.volume*100));mark(v.muted?'silent':'audible');
                });
                v.play().catch(()=>mark('blocked'));
                document.addEventListener('mousemove',()=>{if(nav.style.visibility!=='visible'){
                    nav.style.visibility='visible';mark('hover')}});
                for(const name of ['auxclick','contextmenu','dblclick']){
                    document.addEventListener(name,e=>{e.preventDefault();mark(name)});
                }
                pp.onclick=()=>v.paused?v.play():v.pause();
                vol.onclick=()=>{v.volume=v.volume>0.6?0.35:0.9};
                fs.onclick=()=>document.documentElement.requestFullscreen().catch(()=>mark('fullscreen-error'));
                document.onfullscreenchange=()=>{
                    mark(document.fullscreenElement?'fullscreen':'windowed');
                    if(document.fullscreenElement)setTimeout(()=>document.exitFullscreen(),800);
                };
                </script>";
        }
        public void Dispose(){ResumeTestPage();listener.Stop();pump.Wait(2000);}
    }
}
