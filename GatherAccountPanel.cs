using System.Windows.Forms;

namespace SupraAutoPackLe;

internal sealed class GatherAccountPanel : UserControl
{
    private readonly GatherAccountStore _store;
    private readonly GatherClient? _client;
    private readonly Label _session=new(){AutoSize=true,MaximumSize=new Size(500,0)};
    private bool _sessionBusy;
    public bool SessionBusy=>_sessionBusy;
    private readonly TextBox _username=new(){Width=270,MaxLength=256};
    private readonly TextBox _password=new(){Width=270,MaxLength=512,UseSystemPasswordChar=true};
    private readonly Label _state=new(){AutoSize=true,MaximumSize=new Size(650,0)};
    private readonly Button _save=new(){Text="Lưu tài khoản",Width=145,Height=38};
    private readonly Button _clear=new(){Text="Xóa tài khoản",Width=145,Height=38};
    public GatherAccountPanel(GatherAccountStore store,string heading="Tài khoản tập kết",string? root=null,string? slot=null)
    {
        _store=store;
        _client=root==null?null:new GatherClient(root);
        Dock=DockStyle.Fill;
        var layout=new FlowLayoutPanel{Dock=DockStyle.Fill,FlowDirection=FlowDirection.TopDown,
            WrapContents=false,AutoScroll=true,Padding=new Padding(24)};
        layout.Controls.Add(new Label{Text=heading,AutoSize=true,
            Font=new Font("Segoe UI",16,FontStyle.Bold),Margin=new Padding(3,3,3,18)});
        layout.Controls.Add(new Label{Text=slot=="CLIENT"?"Định danh client được cấp":"Tên đăng nhập",AutoSize=true});
        layout.Controls.Add(_username);
        layout.Controls.Add(new Label{Text=slot=="CLIENT"?"OAuth client secret":"Mật khẩu",AutoSize=true,Margin=new Padding(3,12,3,3)});
        layout.Controls.Add(_password);
        layout.Controls.Add(new Label{Text="Để trống mật khẩu nếu giữ nguyên tài khoản đã lưu.",
            AutoSize=true,MaximumSize=new Size(650,0)});
        var buttons=new FlowLayoutPanel{AutoSize=true,WrapContents=true,MaximumSize=new Size(315,0),Margin=new Padding(0,12,0,8)};
        buttons.Controls.Add(_save);
        buttons.Controls.Add(_clear);
        if(root!=null && slot=="CLIENT")
        {
            var activation=new Button{Text="Kích hoạt máy",Width=145,Height=38};
            activation.Click+=(_,_)=>{
                using var dialog=new Form{Text="Kích hoạt tập kết",Width=380,Height=150,StartPosition=FormStartPosition.CenterParent};
                var entry=new TextBox{Dock=DockStyle.Top,UseSystemPasswordChar=true};
                var ok=new Button{Text="Xác nhận",Dock=DockStyle.Bottom,DialogResult=DialogResult.OK};
                dialog.Controls.Add(entry);dialog.Controls.Add(ok);dialog.AcceptButton=ok;
                if(dialog.ShowDialog(this)!=DialogResult.OK)return;
                try{MessageBox.Show(this,GatherClient.Activate(root,entry.Text)?"Đã kích hoạt tập kết.":"Mật khẩu kích hoạt không đúng.");}
                catch{MessageBox.Show(this,"Không thể lưu kích hoạt trên máy.");}
            };
            buttons.Controls.Add(activation);
        }
        else if(root!=null && slot!=null)
        {
            var test=new Button{Text="Đăng nhập / Kiểm tra",Width=145,Height=38};
            var logout=new Button{Text="Đăng xuất",Width=145,Height=38};
            test.Click+=async(_,_)=>await SessionActionAsync(true,false);
            logout.Click+=async(_,_)=>{
                if(_sessionBusy)return;
                if(MessageBox.Show(this,"Đăng xuất phiên tập kết HY1? Phần mềm chỉ đăng nhập lại khi anh/chị chủ động yêu cầu.",
                    "Đăng xuất tập kết",MessageBoxButtons.YesNo,MessageBoxIcon.Question)==DialogResult.Yes)
                    await SessionActionAsync(false,false);
            };
            buttons.Controls.Add(test);
            buttons.Controls.Add(logout);
            layout.Controls.Add(_session);
            VisibleChanged+=(_,_)=>RefreshSession();
        }
        layout.Controls.Add(buttons);
        layout.Controls.Add(_state);
        Controls.Add(layout);
        _save.Click+=(_,_)=>{Save();RefreshSession();};
        _clear.Click+=(_,_)=>{ClearAccount();RefreshSession();};
        Reload();
        RefreshSession();
    }
    public Task StartSessionAsync()=>SessionActionAsync(true,true);
    private void RefreshSession()
    {
        if(!IsDisposed && !_sessionBusy && _client!=null)_session.Text=_client.SessionStatus();
    }
    private async Task SessionActionAsync(bool login,bool startup)
    {
        if(_client==null||_sessionBusy||IsDisposed)return;
        _sessionBusy=true;
        _session.Text=login?"Đang kiểm tra phiên HY1...":"Đang đăng xuất HY1...";
        try
        {
            using var ct=new CancellationTokenSource(TimeSpan.FromSeconds(150));
            if(startup)await _client.StartAsync(ct.Token);
            else if(login)
            {
                await _client.TestAsync("HY1",ct.Token);
                if(!IsDisposed)MessageBox.Show(this,"Đăng nhập và kiểm tra truy cập HY1 thành công.");
            }
            else
            {
                await _client.LogoutAsync(ct.Token);
                if(!IsDisposed)MessageBox.Show(this,"Đã đăng xuất phiên tập kết HY1.");
            }
        }
        catch(GatherFailure ex){if(!IsDisposed)MessageBox.Show(this,ex.Message,"Tài khoản tập kết",MessageBoxButtons.OK,MessageBoxIcon.Warning);}
        catch{if(!IsDisposed)MessageBox.Show(this,"Không hoàn thành được thao tác phiên tập kết. Kiểm tra kết nối hoặc cấu hình.","Tài khoản tập kết",MessageBoxButtons.OK,MessageBoxIcon.Warning);}
        finally{_sessionBusy=false;RefreshSession();}
    }
    private void Reload()
    {
        _password.Clear();
        try
        {
            var account=_store.Load();
            _username.Text=account?.Username??"";
            _state.Text=account is null?"Chưa lưu tài khoản.":"Đã lưu tài khoản trên Windows.";
        }
        catch
        {
            _username.Clear();
            _state.Text="Không đọc được tài khoản đã lưu. Vui lòng nhập lại.";
        }
    }
    private void Save()
    {
        var username=_username.Text.Trim();
        var password=_password.Text;
        try
        {
            if(password.Length==0)
            {
                var old=_store.Load();
                if(old is not null && string.Equals(old.Username,username,StringComparison.Ordinal))
                    password=old.Password;
            }
            if(username.Length==0 || password.Length==0)
            {
                MessageBox.Show(this,"Vui lòng nhập tên đăng nhập và mật khẩu.","Tài khoản tập kết",
                    MessageBoxButtons.OK,MessageBoxIcon.Warning);
                return;
            }
            if(_client!=null)_client.ChangeSettings(()=>_store.Save(new GatherAccount(username,password)));
            else _store.Save(new GatherAccount(username,password));
            Reload();
        }
        catch(GatherFailure ex){MessageBox.Show(this,ex.Message,"Tài khoản tập kết",MessageBoxButtons.OK,MessageBoxIcon.Warning);}
        catch
        {
            MessageBox.Show(this,"Không thể lưu tài khoản. Vui lòng kiểm tra quyền ghi dữ liệu và nhập lại.",
                "Tài khoản tập kết",MessageBoxButtons.OK,MessageBoxIcon.Error);
        }
        finally { _password.Clear(); }
    }
    private void ClearAccount()
    {
        if(MessageBox.Show(this,"Xóa thông tin tài khoản tập kết đã lưu trên máy?",
            "Tài khoản tập kết",MessageBoxButtons.YesNo,MessageBoxIcon.Question)!=DialogResult.Yes)return;
        try { if(_client!=null)_client.ChangeSettings(_store.Clear);else _store.Clear(); Reload(); }
        catch(GatherFailure ex){MessageBox.Show(this,ex.Message,"Tài khoản tập kết",MessageBoxButtons.OK,MessageBoxIcon.Warning);}
        catch
        {
            MessageBox.Show(this,"Không thể xóa tài khoản đã lưu.","Tài khoản tập kết",
                MessageBoxButtons.OK,MessageBoxIcon.Error);
        }
    }
}
