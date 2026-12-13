import {View,div} from 'gpui-kit';
import {v_flex} from 'gpui-base';
import {TitleBar,PdWorkspace} from 'gpui-component';
import {mountLibrary} from 'gpui-pd';
export default class HelpBrowser extends View {
  init(){mountLibrary('help',JSON.stringify({files:[],examples:[],window_title:'gpui-pd',help_startup:'random'}),'[]');}
  render(){return v_flex().size_full().child(TitleBar.new().child(div().child('gpui-pd'))).child(div().flex_1().min_h_0().child(PdWorkspace('help').size_full()));}
}
