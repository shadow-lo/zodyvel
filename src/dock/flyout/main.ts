import { mount } from 'svelte';
import '../../styles/base.css';
import '../pixel-dock.css';
import './pixel-panel.css';
import Flyout from './Flyout.svelte';

mount(Flyout, { target: document.getElementById('app')! });
